//! Поясница: живот, ремень и то, что над ним свисает.
//!
//! Тело такое, каким его сделали вес и гены: ни ремень, ни ткань его форму не меняют. Живот это
//! тяжёлый мягкий мешок (см. `sack`), он закреплён под рёбрами и в паху. Одежду считаем отдельно и
//! надеваем поверх: у подпоясанного ремень держит живот снизу, и он свисает поверх ремня.
//!
//! Ремень это ровная петля на самом узком месте талии, там его люди и носят. У кого живот большой, у тех узкого места
//! нет, и ремень уходит под живот. Живот его не тянет, петля только становится длиннее вслед за шириной поясницы. Объём живота тот же: ремень выдавливает жир вверх, а тяжесть
//! тянет вниз. Если поясница шире самого длинного ремня, человек не подпоясан: живот лежит в штанах
//! до паха, а туника висит с него прямо.

use crate::flesh::Soft;
use crate::model::Model;
use crate::outline::{Meridians, Outline, WAIST};
use crate::pose;
use crate::sack::{POINTS, Sacks};
use genofond_core::{Person, Sex, Slider, fat};
use glam::{Mat4, Vec2, Vec3};
use std::collections::HashMap;

/// Высота середины ремня на выкройке одежды и половина его ширины, в десятках сантиметров. Там же ремень лежит на теле с большим
/// животом: на 3 см ниже пупка, под животом. У остальных одежда едет по телу вверх, пока ремень не встанет на талию
/// (`Torso::belt_place`). Те же числа в `инструменты/модель/build.py`.
pub const BELT: f32 = 1.75;
pub const HALF: f32 = 0.18;
/// Верхний край белья и пупок, те же числа в `build.py` и в шейдере.
const BRIM: f32 = BELT - HALF - 0.02;
const NAVEL: f32 = 2.08;
/// Выше живота рёбра, ниже паха складки не бывает. Низ туники.
const RIBS: f32 = 3.70;
const UNDER_BREAST: f32 = 3.60;
/// Выше груди ткань уже не сдвигается вслед за ремнём.
const COLLAR: f32 = 4.40;
const GROIN: f32 = 0.0;
const HEM: f32 = -1.36;
/// Ось туловища: x = 0, z = AXIS. Вокруг неё меряем, насколько тело раздалось.
const AXIS: f32 = 0.30;
/// Самый длинный ремень, в сантиметрах. Длиннее не найти, и человек ходит без него.
pub const LONGEST: f32 = 130.0;
/// Какую часть живота вдавливает внутрь свободный ремень. Остальное раздвигает поясницу вперёд.
const SQUEEZE: f32 = 0.35;
/// Одетый живот качается слабее голого: его держат ремень и ткань.
const DRESSED: f32 = 0.86;
/// Насколько живот растекается в стороны, в шагах сглаживания.
const SPREAD: usize = 14;
/// Направления от живота (0) через бок до спины, через 10 градусов.
const BINS: usize = 19;
/// Высоты сетки нейтрального тела: от LOW через каждые STEP.
const ROWS: usize = 34;
const LOW: f32 = -2.0;
const STEP: f32 = 0.2;
/// Поверхность тела меряем рядами через `FLOOR` от паха до груди. Кожа скользит от `HIPS`, спереди до `UNDER`, выше начинается грудь.
/// Теснее `TIGHT` среднего шага ряды на пояснице не стоят.
const FLOOR: f32 = 0.1;
const FLOORS: usize = 36;
const HIPS: usize = 11;
const UNDER: usize = 30;
const TIGHT: f32 = 0.75;
/// Из скольких звеньев сделан ремень.
const LINKS: usize = 36;

type Ring = [f32; BINS];
/// Где живот держится за рёбра в каждом направлении.
type Ends = [Vec2; BINS];
/// Число на каждое направление и высоту.
type Wrap = [[f32; ROWS]; BINS];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    Skin,
    /// Верх туники. Он заходит под подол.
    Tunic,
    Skirt,
    Trousers,
    /// Короткие штаны белья: пояс у них на своём месте, живот свисает поверх, как над ремнём.
    Shorts,
    /// Верх белья и детский комбинезон: лежат на животе.
    Linen,
}

impl Layer {
    fn tunic(self) -> bool {
        matches!(self, Layer::Tunic | Layer::Skirt)
    }

    /// Верхняя одежда: она лежит поверх ремня или под ним.
    fn over(self) -> bool {
        self.tunic() || self == Layer::Trousers
    }
}

/// Точка туловища: в какую сторону от оси она смотрит и как далеко лежит у нейтрального человека.
#[derive(Clone, Copy)]
struct Spot {
    index: usize,
    layer: Layer,
    sin: f32,
    cos: f32,
    bin: f32,
    radius: f32,
    y: f32,
    /// 1 на туловище, 0 на руках.
    share: f32,
}

pub struct Torso {
    spots: Vec<Spot>,
    pub(crate) outline: Outline,
    pub(crate) meridians: Meridians,
    /// Точки кожи около каждого направления и каждой высоты через `FLOOR`, с весами.
    floors: Vec<Vec<Vec<(u32, f32)>>>,
    /// Треугольники туники на груди, боках и животе.
    bodice: Vec<[u16; 3]>,
    /// Радиус нейтрального тела по направлениям и высотам, и он же без рельефа мышц и костей.
    neutral: Wrap,
    even: Wrap,
    /// Какие точки кожи лежат около каждого направления и высоты и с каким весом.
    near: Vec<Vec<(u32, f32)>>,
    /// Точки кожи от паха до пояса и их соседи по сетке, номера в `spots`.
    web: Vec<(u32, Vec<u32>)>,
    /// То же для пояса от таза до груди и насколько там разглаживать кожу у полных.
    loose: Vec<(u32, f32, Vec<u32>)>,
    sacks: Sacks,
}

/// Поверхность тела: в каждом направлении расстояние от оси и высота на каждом ряду.
struct Surface(Vec<Vec<Vec2>>);

impl Surface {
    /// Ямка пупка, желобок позвоночника и щель между ягодицами едут вместе с тем, что рядом: сами они слишком узкие, чтобы мерить по ним уклон.
    fn radius(&self, bin: f32, y: f32) -> f32 {
        let bin = bin.clamp(1.5, 16.0);
        let k = (bin as usize).min(BINS - 2);
        let [near, far] = [k, k + 1].map(|k| {
            let line = &self.0[k];
            let r = line.partition_point(|p| p.y < y).clamp(1, line.len() - 1);
            line[r - 1].x + (line[r].x - line[r - 1].x) * ((y - line[r - 1].y) / (line[r].y - line[r - 1].y)).clamp(0.0, 1.0)
        });
        near + (far - near) * (bin - k as f32)
    }

    /// Куда сдвинуть точку с высоты `y` на `up`, чтобы она осталась на поверхности. Круче 45 градусов тело здесь не бывает.
    fn along(&self, s: &Spot, y: f32, up: f32) -> Vec3 {
        let out = (self.radius(s.bin, y + up) - self.radius(s.bin, y)).clamp(-up.abs(), up.abs());
        Vec3::new(s.sin * out, up, s.cos * out)
    }
}

/// Размеры человека, от которых зависит, как ляжет живот и ткань.
struct Build {
    /// Во сколько раз он мельче взрослого.
    size: f32,
    /// На какой высоте тела лежит ремень.
    belt: f32,
    /// 0, если живот и бёдра не раздались: выкройка подходит как есть. 1 у полных.
    stout: f32,
    belted: bool,
    /// Обхват в каждом направлении: по ремню, прибавка поясницы и бёдер против нейтрального тела.
    hoop: Ring,
    loin: Ring,
    thigh: Ring,
    /// Насколько в каждом направлении тело это уже живот.
    full: Ring,
    /// Складка под животом и верх живота на нейтральном теле.
    fold: Ring,
    ribs: f32,
    /// На сколько поднят пояс и на какой высоте край подола.
    rise: f32,
    hem: f32,
}

/// Что получилось с поясницей этого человека.
pub struct Waist {
    /// На сколько живот выдаётся вперёд против обычного человека, в десятках сантиметров.
    pub belly: f32,
    /// Обхват поясницы там, где носят ремень.
    pub girth_cm: f32,
    pub belted: bool,
    /// На какой высоте нейтрального тела лежит ремень.
    pub belt: f32,
    /// Насколько ремень и туника сжимают кожу под собой: видно это только в одежде.
    pub squeeze: Vec<(usize, Vec3)>,
    /// Кожа живота у пояса белья: 1 выше пояса и открыта, −1 под тканью. У стройного это видно и так, а
    /// большой живот тянет кожу вниз мимо пояса.
    pub bare: Vec<(usize, f32)>,
    /// Насколько мягкая каждая точка живота и ткани над ним.
    pub soft: Vec<(usize, Soft)>,
}

/// Готовый ремень: точки, нормали и место вдоль и поперёк ремня, чтобы рисунок не тянулся.
pub struct Strap {
    pub points: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub along: Vec<Vec3>,
}

fn ramp(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn floor(r: usize) -> f32 {
    0.2 + FLOOR * r as f32
}

fn at(ring: &Ring, bin: f32) -> f32 {
    let k = (bin as usize).min(BINS - 2);
    ring[k] + (ring[k + 1] - ring[k]) * (bin - k as f32)
}

/// Значение между направлениями и высотами.
fn on(wrap: &Wrap, bin: f32, y: f32) -> f32 {
    let row = ((y - LOW) / STEP).clamp(0.0, ROWS as f32 - 1.001);
    let r = row as usize;
    let level = |k: usize| wrap[k][r] + (wrap[k][r + 1] - wrap[k][r]) * row.fract();
    let k = (bin as usize).min(BINS - 2);
    level(k) + (level(k + 1) - level(k)) * (bin - k as f32)
}

fn smooth(ring: Ring) -> Ring {
    std::array::from_fn(|k| (ring[k.saturating_sub(1)] + 2.0 * ring[k] + ring[(k + 1).min(BINS - 1)]) / 4.0)
}

/// Сглаживает по соседним направлениям и высотам.
fn blurred(wrap: &Wrap) -> Wrap {
    let across: Wrap = std::array::from_fn(|k| std::array::from_fn(|r| {
        (wrap[k.saturating_sub(1)][r] + 2.0 * wrap[k][r] + wrap[(k + 1).min(BINS - 1)][r]) / 4.0
    }));
    across.map(|line| std::array::from_fn(|r| (line[r.saturating_sub(1)] + 2.0 * line[r] + line[(r + 1).min(ROWS - 1)]) / 4.0))
}

/// Во сколько раз ребёнок такого возраста мельче взрослого: ремень, складки и припуски ткани тоже.
pub fn size(age: f32) -> f32 {
    0.45 + 0.55 * (age / 16.0).min(1.0)
}

/// Подвигает точку к оси тела на долю `share` её расстояния. За середину тела она так не перейдёт.
fn inward(q: Vec3, share: f32) -> Vec3 {
    Vec3::new(q.x * (1.0 + share), q.y, AXIS + (q.z - AXIS) * (1.0 + share))
}

/// Объём клина между осью и ломаной (x это расстояние от оси), на единицу угла.
fn wedge(path: &[Vec2]) -> f32 {
    path.windows(2).map(|w| (w[0].x * w[0].x + w[0].x * w[1].x + w[1].x * w[1].x) / 6.0 * (w[1].y - w[0].y)).sum()
}

impl Torso {
    /// `arms`: насколько каждая точка принадлежит рукам и голеням, 0..255.
    pub fn new(rest: &[Vec3], arms: impl Fn(usize) -> u8, layers: &[(Layer, &[u16])]) -> Torso {
        let mut spots = vec![];
        for (layer, corners) in layers {
            let mut ids: Vec<usize> = corners.iter().map(|i| *i as usize).filter(|&i| (LOW..4.5).contains(&rest[i].y) && arms(i) < 250).collect();
            ids.sort_unstable();
            ids.dedup();
            spots.extend(ids.into_iter().map(|index| {
                let p = rest[index];
                let radius = p.x.hypot(p.z - AXIS).max(1e-3);
                let (sin, cos) = (p.x / radius, (p.z - AXIS) / radius);
                let bin = p.x.abs().atan2(p.z - AXIS).to_degrees() / 10.0;
                Spot { index, layer: *layer, sin, cos, bin, radius, y: p.y, share: 1.0 - arms(index) as f32 / 255.0 }
            }));
        }
        let skin = || spots.iter().enumerate().filter(|(_, s)| s.layer == Layer::Skin && s.share > 0.9);
        // Окошко вокруг направления и высоты расширяем, пока в него не попадёт кожа.
        let search = |k: usize, r: usize| (1..12).map(move |wide| {
            let (bin, y, wide) = (k as f32, LOW + STEP * r as f32, wide as f32);
            move |s: &Spot| ((1.0 - (s.bin - bin).abs() / (1.2 * wide)).max(0.0)) * ((1.0 - (s.y - y).abs() / (0.25 * wide)).max(0.0))
        });
        // Снаружи тело лежит дальше всего от оси, поэтому радиус берём у самых дальних точек.
        let neutral = std::array::from_fn(|k| std::array::from_fn(|r| {
            search(k, r).find_map(|weight| {
                let far = skin().filter(|(_, s)| weight(s) > 0.25).map(|(_, s)| s.radius).fold(0.0, f32::max);
                (far > 0.0).then_some(far)
            }).unwrap_or(1.0)
        }));
        let near = (0..BINS * ROWS).map(|cell| {
            search(cell / ROWS, cell % ROWS).find_map(|weight| {
                let found: Vec<(u32, f32)> = skin().map(|(i, s)| (i as u32, weight(s))).filter(|f| f.1 > 0.0).collect();
                let sum: f32 = found.iter().map(|f| f.1).sum();
                (sum > 0.0).then(|| found.into_iter().map(|(i, w)| (i, w / sum)).collect())
            }).unwrap_or_default()
        }).collect();
        let place: HashMap<u16, u32> = spots.iter().enumerate().filter(|(_, s)| s.layer == Layer::Skin).map(|(k, s)| (s.index as u16, k as u32)).collect();
        let mut web: std::collections::BTreeMap<u32, Vec<u32>> = Default::default();
        for t in layers.iter().filter(|l| l.0 == Layer::Skin).flat_map(|l| l.1.chunks_exact(3)) {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0]), (t[1], t[0]), (t[2], t[1]), (t[0], t[2])] {
                if let (Some(a), Some(b)) = (place.get(&a), place.get(&b)) {
                    if (GROIN - 0.7..BELT).contains(&spots[*a as usize].y) && !web.entry(*a).or_default().contains(b) {
                        web.entry(*a).or_default().push(*b);
                    }
                }
            }
        }
        let mut wide: std::collections::BTreeMap<u32, Vec<u32>> = Default::default();
        for t in layers.iter().filter(|l| l.0 == Layer::Skin).flat_map(|l| l.1.chunks_exact(3)) {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0]), (t[1], t[0]), (t[2], t[1]), (t[0], t[2])] {
                if let (Some(a), Some(b)) = (place.get(&a), place.get(&b)) {
                    let near = wide.entry(*a).or_default();
                    if !near.contains(b) { near.push(*b); }
                }
            }
        }
        let loose = wide.into_iter().map(|(k, near)| {
            let s: &Spot = &spots[k as usize];
            // Ямку пупка и низ груди не трогаем.
            let navel = ramp(0.16, 0.34, (s.sin * s.radius).hypot(s.y - NAVEL) + if s.cos < 0.0 { 1.0 } else { 0.0 });
            let top = if s.bin < 8.0 { 1.0 - ramp(3.0, 3.5, s.y) } else { 1.0 - ramp(3.3, 3.9, s.y) };
            (k, ramp(1.30, 1.70, s.y) * top * navel * s.share, near)
        }).filter(|p| p.1 > 0.0).collect();
        let bodice = layers.iter().filter(|l| l.0 == Layer::Tunic).flat_map(|l| l.1.chunks_exact(3))
            .filter(|t| t.iter().all(|&i| { let p = rest[i as usize]; (1.6..5.0).contains(&p.y) && p.x.abs().atan2(p.z - AXIS) < 2.5 && arms(i as usize) < 200 }))
            .map(|t| [t[0], t[1], t[2]]).collect();
        let skin = layers.iter().find(|l| l.0 == Layer::Skin).map_or(&[][..], |l| l.1);
        let outline = Outline::new(rest, skin, |i| arms(i) < 26 && rest[i].x.abs() < 2.0);
        // Какие точки кожи лежат около каждой высоты: узко по высоте, иначе не видно, где ряды сели друг на друга.
        let floors = (0..BINS).map(|k| (0..FLOORS).map(|r| {
            let weigh = |high: f32| -> Vec<(u32, f32)> {
                let near: Vec<(u32, f32, f32)> = spots.iter().enumerate().filter(|(_, s)| s.layer == Layer::Skin && s.share > 0.5).filter_map(|(i, s)| {
                    let (a, b) = ((s.bin - k as f32) / 0.8, (s.y - floor(r)) / high);
                    let w = (-0.5 * (a * a + b * b)).exp();
                    (w > 0.02).then_some((i as u32, w, s.y - floor(r)))
                }).collect();
                // Прямая по соседним точкам, а не среднее: между рядами сетки среднее стояло бы ступенькой.
                let sum = |f: &dyn Fn(f32, f32) -> f32| near.iter().map(|n| f(n.1, n.2)).sum::<f32>();
                let (all, first, second) = (sum(&|w, _| w), sum(&|w, y| w * y), sum(&|w, y| w * y * y));
                let whole = all * second - first * first;
                if whole < 0.02 * (all * high).powi(2) { return vec![]; }
                near.iter().map(|(i, w, y)| (*i, w * (second - first * y) / whole)).collect()
            };
            // Ниже поясницы ряды сетки редкие: по узкому окошку уклон ягодиц вышел бы случайным.
            [0.07, 0.12, 0.25, 0.6].into_iter().skip(if r < HIPS { 2 } else { 0 }).map(weigh).find(|n| !n.is_empty()).unwrap_or_default()
        }).collect()).collect();
        let meridians = Meridians::new(rest, skin, |i| arms(i) < 26 && rest[i].x.abs() < 2.0);
        Torso { spots, floors, meridians, outline, bodice, neutral, web: web.into_iter().collect(), loose, even: (0..3).fold(neutral, |wrap, _| blurred(&wrap)), near, sacks: Sacks::new() }
    }

    /// Среднее по коже около каждого направления и высоты.
    fn wrap(&self, value: impl Fn(&Spot) -> f32) -> Wrap {
        let values: Vec<f32> = self.spots.iter().map(value).collect();
        std::array::from_fn(|k| std::array::from_fn(|r| self.near[k * ROWS + r].iter().map(|(i, w)| values[*i as usize] * w).sum()))
    }

    /// На сколько тело раздалось против нейтрального. Меряем в долях: ребёнок меньше весь целиком.
    fn wider(&self, points: &[Vec3]) -> Wrap {
        let share = self.wrap(|s| (points[s.index].x * s.sin + (points[s.index].z - AXIS) * s.cos + 0.5) / (s.radius + 0.5) - 1.0);
        std::array::from_fn(|k| std::array::from_fn(|r| (self.neutral[k][r] + 0.5) * share[k][r]))
    }

    /// Поверхность тела в каждом направлении: высота и расстояние от оси на каждом ряду.
    fn surface(&self, points: &[Vec3]) -> Surface {
        Surface((0..BINS).map(|k| {
            let mut line: Vec<Vec2> = self.floors[k].iter().enumerate().map(|(r, near)| near.iter().fold(Vec2::new(0.0, floor(r)), |sum, (i, w)| {
                let s = &self.spots[*i as usize];
                let q = points[s.index];
                sum + Vec2::new(q.x * s.sin + (q.z - AXIS) * s.cos, q.y - s.y) * *w
            })).collect();
            (1..FLOORS).for_each(|r| line[r].y = line[r].y.max(line[r - 1].y + 1e-3));
            line
        }).collect())
    }

    /// Кожа скользит по телу. Короткая поясница, длинные ноги и мужской склад сжимают ряды кожи у талии каждый понемногу, а вместе
    /// складывали её поперёк. Здесь ряды разъезжаются ровнее, а форма остаётся прежней: каждая точка переезжает по самой поверхности.
    /// `from`: с какого ряда начинать, ниже они стоят. `amount`: насколько это делать. У полных живот лепит `arrange`.
    fn slide(&self, points: &mut [Vec3], from: usize, amount: f32) {
        if amount <= 0.0 { return; }
        let surface = self.surface(points);
        // На сколько переезжает каждый ряд.
        let up: Vec<[f32; FLOORS]> = surface.0.iter().enumerate().map(|(k, line)| {
            let last = (UNDER + k.saturating_sub(6)).min(FLOORS - 1);
            let even = (line[last].y - line[from].y) / (last - from) as f32;
            let least = (from..last).map(|r| line[r + 1].y - line[r].y).fold(f32::MAX, f32::min);
            let kept = ((1.0 - TIGHT) * even / (even - least).max(1e-4)).min(1.0);
            let mut up = [0.0; FLOORS];
            for r in from + 1..last {
                up[r] = up[r - 1] + (line[r].y - line[r - 1].y - even) * (kept - 1.0);
            }
            up
        }).collect();
        for s in self.spots.iter().filter(|s| s.share > 0.0) {
            let row = ((s.y - floor(0)) / FLOOR).clamp(0.0, FLOORS as f32 - 1.001);
            let (r, k) = (row as usize, (s.bin as usize).min(BINS - 2));
            let level = |k: usize| up[k][r] + (up[k][r + 1] - up[k][r]) * row.fract();
            let up = (level(k) + (level(k + 1) - level(k)) * (s.bin - k as f32)) * s.share * amount;
            points[s.index] += surface.along(s, points[s.index].y, up);
        }
    }

    /// Собирает живот и поясницу: тело и бельё как есть, а верхнюю одежду как она лежит с ремнём.
    /// `scale`: во сколько раз потом вырастет тело.
    pub fn settle(&self, p: &Person, points: &mut [Vec3], scale: f32) -> Waist {
        // Живот полных лепит `arrange`, у остальных тело плавное в любом направлении. Ткань едет вместе с кожей.
        let slim = 1.0 - ramp(54.0, 66.0, p.weight);
        let smooth = |points: &mut [Vec3]| {
            if slim <= 0.0 { return; }
            let bust = if p.sex == genofond_core::Sex::Female { ramp(16.0, 18.0, p.age) } else { 0.0 };
            let lines = self.meridians.fair(points, size(p.age), bust);
            // Круглый живот тоже лепит `arrange`, каким бы стройным ни был человек.
            let paunch = ramp(0.24, 0.55, on(&self.wider(points), 0.0, 2.2) / size(p.age));
            for s in &self.spots {
                let out = Meridians::shift(&lines, points[s.index].y, s.bin * 10.0) * s.share * slim * (1.0 - paunch * ramp(11.0, 8.0, s.bin));
                points[s.index] += Vec3::new(s.sin, 0.0, s.cos) * out;
            }
        };
        self.slide(points, HIPS, slim);
        let line = self.outline.fair(points, size(p.age), ramp(62.0, 82.0, p.weight));
        for s in &self.spots {
            points[s.index].x += line.shift(points[s.index], s.y) * s.share;
        }
        smooth(points);
        let mut dressed = points.to_vec();
        let mut waist = self.arrange(p, &mut dressed, scale, true);
        if !waist.belted {
            points.copy_from_slice(&dressed);
            return waist;
        }
        let body = self.arrange(p, points, scale, false);
        // Живот и пояс белья легли на своё место: у края живота могла остаться ступенька.
        smooth(points);
        waist.bare = body.bare;
        // Под туникой живот держит ремень, поэтому качается он там не так, как без одежды.
        let table = |all: Vec<(usize, Soft)>| { let mut table = vec![None; points.len()]; all.into_iter().for_each(|(i, soft)| table[i] = Some(soft)); table };
        let (strapped, own) = (table(std::mem::take(&mut waist.soft)), table(body.soft));
        waist.soft = self.spots.iter().filter_map(|s| {
            let belted = strapped[s.index];
            let under = belted.unwrap_or_default();
            let soft = if s.layer.over() { belted? } else { Soft { loose_dressed: under.loose_dressed, held_dressed: under.held, ..own[s.index]? } };
            Some((s.index, soft))
        }).collect();
        for s in &self.spots {
            match s.layer {
                Layer::Skin => waist.squeeze.push((s.index, dressed[s.index] - points[s.index])),
                Layer::Linen | Layer::Shorts => {}
                _ => points[s.index] = dressed[s.index],
            }
        }
        waist
    }

    /// Где на этом теле носят ремень: на самом узком месте между бёдрами и рёбрами, если смотреть спереди. У кого живот большой,
    /// у того ремень под ним. Место меняется плавно, без скачков.
    fn belt_place(&self, wider: &Wrap, size: f32) -> f32 {
        let wide = |y: f32| [8.0, 9.0, 10.0].iter().map(|bin| on(&self.even, *bin, y) + on(wider, *bin, y)).sum::<f32>() / 3.0;
        let rows: Vec<(f32, f32)> = (0..=18).map(|k| 1.95 + 0.05 * k as f32).map(|y| (y, wide(y))).collect();
        let least = rows.iter().map(|r| r.1).fold(f32::MAX, f32::min);
        let (sum, all) = rows.iter().fold((0.0, 0.0), |(sum, all), (y, w)| { let near = (-(w - least) / (0.018 * size)).exp(); (sum + y * near, all + near) });
        let belly = on(wider, 0.0, 2.2).max(on(wider, 0.0, 1.8)) / size;
        let waist = (sum / all).clamp(WAIST[0], WAIST[1]);
        waist + (BELT - waist) * ramp(0.22, 0.82, belly)
    }

    /// Одежда скроена с ремнём на высоте `BELT`. Чтобы ремень лёг на высоту `place`, ткань едет по телу вверх: верх туники до груди
    /// собирается, подол и брюки вытягиваются. Возвращает точки с их новыми местами на теле.
    fn slid(&self, points: &mut [Vec3], higher: &Wrap, place: f32, size: f32) -> Vec<Spot> {
        let shift = place - BELT;
        let (over, under) = (BELT + HALF, BELT - HALF);
        // Поверхность этого тела такая, какая она есть: с грудью, боками и ягодицами.
        let skin = self.wrap(|s| points[s.index].x * s.sin + (points[s.index].z - AXIS) * s.cos);
        self.spots.iter().map(|s| {
            let still = match s.layer { Layer::Tunic => COLLAR, Layer::Skirt => HEM, Layer::Trousers => -0.9, _ => return *s };
            let part = if s.layer == Layer::Tunic { ((still - s.y) / (still - over)).clamp(0.0, 1.0) } else { ((s.y - still) / (under - still)).clamp(0.0, 1.0) };
            let y = s.y + shift * part;
            // Ткань на новом месте ложится на тело, которое там, с прежним припуском. Рельеф старого места с собой не берём:
            // под ремнём оказалась бы грудь, а на талии ягодицы.
            let q = points[s.index];
            let own = q.x * s.sin + (q.z - AXIS) * s.cos - on(&skin, s.bin, s.y);
            let loose = size * (s.radius - on(&self.even, s.bin, s.y)).max(0.0) + 0.05;
            let keep = own + (own.clamp(0.0, loose) - own) * ramp(0.05, 0.40, (y - s.y).abs());
            let out = on(&skin, s.bin, y) + keep;
            let up = q.y + y - s.y + on(higher, s.bin, y) - on(higher, s.bin, s.y);
            points[s.index] = q.lerp(Vec3::new(s.sin * out, up, AXIS + s.cos * out), s.share);
            Spot { y, radius: s.radius + on(&self.even, s.bin, y) - on(&self.even, s.bin, s.y), ..*s }
        }).collect()
    }

    /// Раскладывает живот. `belt`: можно ли подпоясать, если ремня такой длины хватит.
    fn arrange(&self, p: &Person, points: &mut [Vec3], scale: f32, belt: bool) -> Waist {
        let size = size(p.age);
        // Живот малыша уже есть в самой модели, пояса у комбинезона нет. Мешок клал живот поверх паховых складок взрослого,
        // а они сходятся уголком: под мешковиной выходил клин. Взрослым всё это становится понемногу.
        let grown = ramp(3.0, 13.0, p.age);
        let wider = self.wider(points);
        let higher = self.wrap(|s| points[s.index].y - s.y);
        let ring = |wrap: &Wrap, y: f32| -> Ring { std::array::from_fn(|k| on(wrap, k as f32, y)) };
        let back = |level: f32| (9..BINS).map(|k| on(&higher, k as f32, level)).sum::<f32>() / (BINS - 9) as f32;
        // 1 на животе, 0 на боках и спине.
        let front: Ring = std::array::from_fn(|k| 1.0 - ramp(4.0, 10.0, k as f32));

        let place = if belt { self.belt_place(&wider, size) } else { BELT };
        let spots = self.slid(points, &higher, place, size);
        let surface = self.surface(points);
        // 1, если ремень на талии, а не под животом. Тогда низ живота остаётся под ним, а не выдавливается наверх.
        let raised = ramp(0.08, 0.40, place - BELT);
        let squeezed_from = GROIN + (place - HALF - 0.20 - GROIN) * raised;
        // Поясница раздаётся во все стороны, а спереди ремень вдавливает живот. Хватит ли ремня, решает свободный обхват.
        let here = ring(&wider, place);
        let side = (here[8] + here[9] + here[10]) / 3.0;
        let squeezed = |by: f32, least: f32| smooth(std::array::from_fn(|k| if here[k] > 0.0 { (here[k] * (1.0 - by * front[k])).max(here[k].min(least * side)) } else { here[k] }));
        let hooped = |loin: &Ring| -> Ring { std::array::from_fn(|k| self.neutral_at(k, place) + loin[k]) };
        let mut loin = squeezed(SQUEEZE, 1.0);
        let mut hoop = hooped(&loin);
        let outline: Vec<Vec2> = (0..2 * BINS).map(|k| {
            let (bin, sign) = if k < BINS { (k, 1.0) } else { (2 * BINS - 1 - k, -1.0) };
            let angle = (bin as f32 * 10.0).to_radians();
            Vec2::new(angle.sin() * sign, angle.cos()) * hoop[bin]
        }).collect();
        let girth_cm = perimeter(&hull(outline)) * scale * 10.0;
        let belted = belt && girth_cm <= LONGEST;

        // Снизу живот держится за складку: у верхнего края ремня или, без ремня, за паховую. Она идёт
        // от лобка вверх к тазовым костям. У тугого живота низ выше: он держит себя сам.
        let firm = fat::firmness(p);
        let thigh = ring(&wider, -0.9);
        let tight = ramp(-0.35, 0.20, firm);
        if belted {
            // Затянутый ремень утоплен под живот, как на фотографиях: мягкий он вдавливает глубоко, крепкий слабее.
            // Иначе он стоял бы дальше груди, и живот над ним шёл бы от неё прямым скатом.
            loin = squeezed(0.65 - 0.20 * tight, 0.5 + 0.35 * tight);
            hoop = hooped(&loin);
        }
        // У стройного живот лежит в паховых складках, а они сходятся уголком. Как только он вырос, он накрывает
        // их, и низ у него ровный от бедра до бедра: содержимое мягкое и давит одинаково во все стороны.
        // Ещё больше, и он свисает. Оба числа: 0 у стройного, 1 у большого.
        let wide = on(&wider, 0.0, 2.2) / size;
        // Растёт всё это с весом ровно, без скачка: раньше живот до ста килограммов был почти плоским, а на 110 сразу висел мешком.
        let (most, farther) = if p.sex == Sex::Male { (1.06, 0.47) } else { (0.86, 0.42) };
        let grows = ramp(0.24, 0.70, wide);
        let (round, heavy) = if belted { (0.0, 0.0) } else { (grows, ramp(0.28, 0.95 * most, wide)) };
        // Насколько вперёд он выдаётся: глубина как у живых людей того же веса (ANSUR II), а у самых полных ещё на несколько сантиметров больше.
        // Ремень и туника живота не прячут: одевшись, полный не худеет (слова владельца, 29.12).
        // У старых кожа не держит: такой живот уходит вниз, а не вперёд. У кого жир и так весь в животе, тем добавлять нечего.
        let own = 1.0 - p.signed(Slider::Belly).abs();
        let reach = self.neutral(0.0, 2.2) + on(&wider, 0.0, 2.2) + farther * own * size * ramp(0.35, most, wide) - 0.30 * size * ramp(-0.35, -0.75, firm) * ramp(0.35, most, wide);
        // Тугой живот стоит шаром, мягкий ещё и висит.
        let apron = heavy * (1.0 - 0.6 * tight);
        let mut fold: Ring = std::array::from_fn(|k| if belted { place + HALF } else {
            let small = GROIN + 0.1 + 0.25 * tight + 0.45 * ramp(1.0, 7.0, k as f32);
            // Большой живот складку закрывает, а сама она выше лобка: так он свисает с неё полным круглым низом.
            let big = GROIN + 0.48 + 0.25 * tight + 0.4 * (1.0 - (k as f32 * 10.0).min(90.0).to_radians().cos());
            small + (big - small) * round
        });
        // На какой высоте складка на этом теле. У длинных ног и длинной поясницы таз сжат, поэтому поднимается каждая высота по-своему.
        let lifted = |fold: &Ring| -> Ring { std::array::from_fn(|k| fold[k] + back(fold[k].min(BRIM))) };
        // Большой живот висит уже не на рёбрах, а на всей груди и тянет кожу оттуда.
        // У женщин он начинается под грудью: сама она живота не держит.
        let ribs = if p.sex == Sex::Male { RIBS + 0.45 * ramp(0.5, 1.7, on(&wider, 0.0, 2.2)) } else { UNDER_BREAST };
        let high = ((ribs - LOW) / STEP) as usize;
        // Живот у полных как груша: чем выше, тем уже, чем ниже, тем толще. Под грудью он отступает к рёбрам,
        // и этот объём стекает вниз.
        let ends: Ends = std::array::from_fn(|k| {
            let slim = 0.12 * size * apron * (1.0 - ramp(5.0, 10.0, k as f32));
            Vec2::new(self.neutral_at(k, ribs) + on(&wider, k as f32, ribs) - slim, ribs + on(&higher, k as f32, ribs))
        });
        // Ниже подола живот не достаёт: до середины бедра ему не дают опуститься сами ноги.
        let hem = HEM + back(HEM);
        let floor = hem + 0.45;
        // Живот над такой складкой: насколько тело раздалось под ней, где кончается бедро, где кожа отходит
        // от тела и сам живот.
        let lay = |fold: &Ring| -> (Ring, Ring, Ring, Vec<Sack>) {
            let base: Ring = if belted { [place + HALF + back(place); BINS] } else { lifted(fold) };
            let below: Ring = if belted { loin } else {
                // Складка под животом есть только спереди: к бокам она сходит на нет, и бедро остаётся ровным.
                smooth(std::array::from_fn(|k| {
                    let own = on(&wider, k as f32, fold[k]);
                    // Большой живот прижимает и лобок, иначе под ним торчал бы клювик.
                    let pressed = own.min(thigh[k].max(0.0) + 0.25 - 0.15 * round);
                    pressed + (own - pressed) * ramp(4.0, 8.0, k as f32)
                }))
            };
            let edge: Ring = std::array::from_fn(|k| self.neutral_at(k, if belted { place } else { fold[k] }) + below[k] + if belted { 0.07 * size } else { 0.0 });
            // Между лобком и бедром у тела впадина. Большой живот в неё не уходит, а лежит поверх ровной дугой.
            let oval = |k: usize| { let (sin, cos) = (k as f32 * 10.0).to_radians().sin_cos(); 1.0 / (cos / edge[0]).hypot(sin / edge[9]) };
            let wall: Ring = std::array::from_fn(|k| edge[k] + if k < 9 { (oval(k) - edge[k]).max(0.0) * round } else { 0.0 });
            // Снизу большой живот полный и лежит на бёдрах, поэтому складка под ним глубоко, у самого тела. К бокам
            // она мельчает, иначе свисающий край обрывался бы там ребром.
            let edge: Ring = std::array::from_fn(|k| wall[k] - 0.8 * size * ramp(0.55, 1.0, apron) * (1.0 - ramp(4.5, 9.0, k as f32)));

            // Объём живота в каждом направлении: что было над складкой и что выдавлено из-под ремня.
            let mut volume: Ring = std::array::from_fn(|k| {
                let (start, end) = (Vec2::new(edge[k], base[k]), ends[k]);
                let low = ((fold[k] - LOW) / STEP).ceil() as usize;
                let mut path = vec![start];
                path.extend((low..=high).map(|r| Vec2::new(self.neutral[k][r] + wider[k][r], LOW + STEP * r as f32 + higher[k][r])));
                path.push(end);
                let pressed: f32 = (0..low).filter(|r| LOW + STEP * *r as f32 > squeezed_from).map(|r| {
                    let (was, now) = (self.neutral[k][r] + wider[k][r], self.neutral[k][r] + below[k] + 0.08);
                    (was * was - now * now).max(0.0) / 2.0 * STEP
                }).sum();
                // Всё, что было под ремнём или ниже складки, уходит наверх, в мешок.
                (wedge(&path) - wedge(&[start, end]) + pressed).max(0.0) * (1.0 - ramp(10.0, 14.0, k as f32))
            });
            // Содержимое мягкое и растекается: соседние места живота делят давление между собой.
            for _ in 0..SPREAD {
                volume = smooth(volume);
            }
            // У большого живота давление на одной высоте везде одинаковое, поэтому он и по бокам толстый:
            // спереди низ виден широкой буквой U, а не углом.
            let front: Ring = std::array::from_fn(|k| 1.0 - ramp(4.0, 11.0, k as f32));
            let total = volume.iter().sum::<f32>() / front.iter().sum::<f32>();
            // Там, где живот лёг на бёдра, их общий объём посчитан дважды: убираем лишнее.
            let once = 1.0 - 0.06 * apron;
            volume = std::array::from_fn(|k| once * (volume[k] + (total * front[k] - volume[k]) * (if belted { 0.95 - 0.25 * ramp(40.0, 75.0, p.age) } else { 0.7 } - 0.4 * p.signed(Slider::Belly).max(0.0)) * grows));
            // Тяжёлым живот считается сверх обычного: без ремня в мешке и та часть, что была бы под ним.
            let usual = if belted { 0.5 } else { 1.6 };
            let hung = |more: f32| -> Vec<Sack> { (0..BINS).map(|k| {
                // Большой живот и выпирает вперёд, и свисает. Запас кожи у него по всей ширине одинаковый,
                // поэтому низ ровный и одной дугой уходит к бедру. Сзади кожу держит таз.
                let side = ramp(7.0, 12.0, k as f32);
                // Тугость снята с фотографий: самое выпуклое место на 0,34–0,46 высоты живота, а верх над ним круглится.
                // С более дряблой кожей верх шёл бы от груди прямым скатом. Ремень подпирает живот, и тот ещё круглее.
                // Поверх ремня он у молодых ложится ровной дугой, без клина над пряжкой. У старых кожа не держит, и он свисает.
                let slack = ramp(40.0, 75.0, p.age);
                let holds = 0.25 * grows * (1.0 - slack);
                let firm = if belted { (0.8 * firm + 0.3 + holds - 0.10 * slack).clamp(-0.10 + holds - 0.12 * slack, 0.40 + 0.2 * holds) } else { firm + ((0.6 * firm).clamp(-0.12, 0.10) - firm) * apron };
                let weight = if belted { 0.0 } else { 0.42 * (1.0 - apron) };
                let skin = Skin { firm: firm + (0.2 - firm).max(0.0) * side, usual, slack: 0.3 * apron * (1.0 - side), weight };
                Sack::new(&self.sacks, Vec2::new(edge[k], base[k]), ends[k], volume[k] * more, skin, floor)
            }).collect() };
            // Объём подбираем так, чтобы живот выдавался вперёд ровно на столько, на сколько положено при таком весе.
            let far = |sacks: &[Sack]| sacks[..3].iter().map(|s| s.apex().0.x).sum::<f32>() / 3.0;
            let mut sacks = hung(1.0);
            if grows > 0.0 {
                let (mut low, mut high) = (0.4, if belted { 4.0 } else { 2.2 });
                for _ in 0..8 {
                    let middle = 0.5 * (low + high);
                    if far(&hung(middle)) < reach { low = middle } else { high = middle }
                }
                sacks = hung(1.0 + (0.5 * (low + high) - 1.0) * grows * (0.25 + 0.75 * own));
            }
            (below, wall, edge, sacks)
        };
        let (mut below, mut wall, mut edge, mut sacks) = lay(&fold);
        if round > 0.0 {
            for _ in 0..3 {
                level_out(&mut fold, &sacks, round, self.neutral(0.0, 2.2));
                (below, wall, edge, sacks) = lay(&fold);
            }
        }
        // Живот и бока это одна кривая, на спине остаётся обычная форма. У стройных живота нет вовсе.
        let fat = (ramp(0.03, 0.10, sacks[..7].iter().map(|s| s.area).fold(0.0, f32::max)) * grown).max(round);
        let full: Ring = std::array::from_fn(|k| fat * (1.0 - ramp(8.0, 13.0, k as f32)));

        // Без ремня верх штанов и белья лежит на животе ровно, на своей высоте, а низ живота внутри них.
        // Большой живот тянет кожу за собой: пупок опускается на самое выпуклое место, а спереди и пояс
        // белья уходит за ним под живот. Чем дальше к бокам, тем меньше.
        // Пояс белья у стройного лежит на теле ровной наклонной петлёй: спереди ниже, сзади выше. Раньше его равняли по спине, и бок над
        // ним собирался уступом. Горизонтально он лежит только у больших животов.
        let lies: Ring = std::array::from_fn(|k| on(&higher, k as f32, BRIM));
        let slant = |k: usize| (k as f32 * 10.0).to_radians().cos();
        let mean = lies.iter().sum::<f32>() / BINS as f32;
        let tilt = (0..BINS).map(|k| (lies[k] - mean) * slant(k)).sum::<f32>() / (0..BINS).map(|k| slant(k).powi(2)).sum::<f32>();
        let level: Ring = std::array::from_fn(|k| { let own = mean + tilt * slant(k); BRIM + own + (back(BELT) - own) * round });
        let navel = (NAVEL - BRIM) / (ribs - BRIM);
        let low = ((sacks[0].apex().1 - navel) / (1.0 - navel)).max(0.1);
        let drop = (level[0] - sacks[0].at(low).y).max(0.0) * apron;
        // У круглого живота складка к бокам поднимается до самого пояса и выше. Там пояс лежит уже на бедре, а не на животе.
        let base = lifted(&fold);
        let on_hip: Ring = std::array::from_fn(|k| ramp(-0.35, -0.05, base[k] - level[k]));
        let brim: Ring = std::array::from_fn(|k| sacks[k].crossing(level[k] - drop * (1.0 - ramp(1.0, 10.0, k as f32))).max(low.min(0.1)) * (1.0 - on_hip[k]));
        // Пояс белья при этом остаётся на бёдрах, а спереди уходит в складку под животом. На сам живот он
        // выходит только сбоку, где свисать уже нечему: под навесом ткань завернулась бы наизнанку.
        // Пока живот небольшой, пояс лежит где обычно. Под живот он уходит чуть раньше, чем тот начнёт свисать,
        // иначе ткань обтянула бы свисающий край.
        let over = ramp(0.08, 0.72, apron);
        let under: Ring = std::array::from_fn(|k| over * (1.0 - ramp(7.5, 12.5, k as f32)));
        let band: Ring = std::array::from_fn(|k| sacks[k].crossing(level[k]) * (1.0 - under[k]) * (1.0 - on_hip[k]));
        // Край белья прячется под кожу, пока он в складке. Там, где он вышел на бок, ткань лежит на коже.
        let sink: Ring = std::array::from_fn(|k| 0.30 * (over * (1.0 - ramp(0.02, 0.14, band[k]))).max(ramp(0.02, 0.18, under[k]) * (1.0 - ramp(0.75, 0.95, over))) * (1.0 - ramp(10.0, 13.0, k as f32)));
        // На бедре и на спине живота нет, и пояс лежит просто на своей высоте. Взятая через мешок, она выворачивала кожу на пояснице.
        let direct: Ring = std::array::from_fn(|k| ramp(8.0, 13.0, k as f32).max(on_hip[k]));
        let height = |of: &Ring| -> Ring { std::array::from_fn(|k| { let own = sacks[k].at(of[k]).y; own + (level[k] - own) * direct[k] }) };
        let (level, band_level) = (height(&brim), height(&band));
        // Насколько тесно здесь лежат высоты: у короткого туловища теснее. Выравнивая пояс, этого не меняем, иначе бок над ним ломается.
        let pace: Ring = std::array::from_fn(|k| 1.0 + (on(&higher, k as f32, BRIM + 0.4) - on(&higher, k as f32, BRIM - 0.4)) / 0.8 * (1.0 - round));
        let (mut bare, mut soft) = (vec![], vec![]);
        // Насколько близко точка к поясу белья: вместе с ним она переезжает по высоте.
        let nearby = |y: f32| (1.0 - ramp(0.0, 1.3 - 0.5 * round, (y - BRIM).abs())) * grown.max(round);
        // Ниже складки кожа едет за поясом так же, как над ней, иначе ряды у складки разошлись бы. Только под большим животом она стоит.
        for s in spots.iter().filter(|s| !belted && !s.layer.tunic() && s.y <= at(&fold, s.bin)) {
            let mine = 1.0 - round * (1.0 - at(&direct, s.bin));
            let y = points[s.index].y;
            let up = (at(if s.layer == Layer::Shorts { &band_level } else { &level }, s.bin) + (s.y - BRIM) * at(&pace, s.bin) - y) * nearby(s.y) * mine * s.share;
            points[s.index] += surface.along(s, y, up);
        }
        // На сколько живот свисает ниже складки.
        let hangs: Ring = smooth(std::array::from_fn(|k| sacks[k].skin[0].y - sacks[k].lowest()));
        for s in spots.iter().filter(|s| s.y > at(&fold, s.bin) && s.y < ribs) {
            let fold = at(&fold, s.bin);
            let own = ((BRIM - fold) / (ribs - fold)).max(0.0) * (1.0 - at(&on_hip, s.bin));
            let mut q = points[s.index];
            let up = (s.y - fold) / (ribs - fold);
            // Полнея, тело сдвигает точки и вокруг себя: бёдра уходят вперёд. Живот у складки идёт за ними,
            // иначе ряды над ней и под ней расходятся зубцами. Под большим свисающим животом складки не видно.
            let follow = if belted || s.layer.tunic() { 0.0 } else { (1.0 - ramp(0.15, 0.60, at(&hangs, s.bin))) * (1.0 - ramp(0.3, 1.0, up)) };
            let turned = Vec2::new(s.sin, s.cos).lerp(Vec2::new(q.x, q.z - AXIS).normalize_or(Vec2::new(s.sin, s.cos)), follow).normalize();
            let bin = (turned.x.abs().atan2(turned.y).to_degrees() / 10.0).min(BINS as f32 - 1.0);
            let cloth = s.layer == Layer::Shorts;
            let (area, now) = (along(&sacks, s.bin, |s| s.area), at(if cloth { &band } else { &brim }, s.bin));
            // Внизу кожа тянется сильнее, поэтому пупок остаётся спереди.
            let stretch = |up: f32| up.powf(stretching(area));
            let place = if belted {
                // Над ремнём ткань сгибается круто, поэтому ряды идут ровно: реже внизу, и круглый низ вышел бы углом.
                up
            } else if s.layer.tunic() {
                stretch(up)
            } else if up < own {
                now * (up / own).powf(0.85)
            } else {
                now + (1.0 - now) * (up - own) / (1.0 - own)
            };
            if !belted && !s.layer.tunic() {
                q += surface.along(s, q.y, (at(if cloth { &band_level } else { &level }, s.bin) + (s.y - BRIM) * at(&pace, s.bin) - q.y) * nearby(s.y) * s.share);
            }
            // Изгиб талии остаётся там, где он есть. Рельеф мышц под жиром не виден, а пупок виден.
            let chord = |bin: f32| { let (a, b) = (at(&edge, bin), along_ends(&ends, bin)); a + (b - a) * up };
            let even = on(&self.even, s.bin, s.y);
            // На свисающем животе её уже нет: он закрыл талию спереди, она видна только на боках.
            let dent = (on(&self.even, bin, s.y) + on(&wider, bin, s.y) - chord(bin)).min(0.0) * (1.0 - apron * (1.0 - ramp(6.0, 10.0, bin)));
            // Ямка пупка сходит на нет понемногу: с резким краем над ней у толстых выходила ступенька и ловила свет.
            let navel = 1.0 - ramp(0.09, 0.22, (s.sin * s.radius).hypot(0.9 * (s.y - NAVEL + 0.02)));
            let muted = 1.0 - (0.8 * ramp(0.04, 0.16, area)).max(0.95 * apron);
            let relief = size * (s.radius - even).clamp(-0.15, 0.30) * (muted + (1.0 - muted) * navel);
            let mut r = along(&sacks, bin, |s| s.at(place)).x + dent + relief;
            if !belted {
                // Сбоку складки нет, поэтому живот начинается ровно там, где кончается бедро.
                let own = q.x.hypot(q.z - AXIS) - on(&self.even, bin, s.y) - on(&wider, bin, s.y) - relief;
                r += own * ramp(4.0, 8.0, s.bin) * (1.0 - ramp(0.0, 0.5, up)) * (1.0 - apron * ramp(0.0, 0.06, place));
            }
            let covered = ((place - at(&band, s.bin)) / 0.02 + 1.0).clamp(-1.0, 1.0);
            if s.layer == Layer::Skin && !belted && heavy > 0.0 && s.bin < 11.0 {
                // Под бельём кожа собрана в складку, и нормали там смотрят куда попало: поджимаем её к оси сами.
                r -= 0.14 * size * (-covered).max(0.0) * s.share;
            }
            if !belted && !s.layer.tunic() {
                // Пока пояс белья ещё лежит на животе, а не под ним, край его чуть отстоит от кожи: иначе из неё торчали зубчики.
                let rim = (1.0 - ramp(0.0, 0.16, (place - at(&band, s.bin)).abs())) * (1.0 - ramp(0.0, 0.12, at(&under, s.bin))) * grows * size;
                r += rim * if cloth { 0.055 } else { -0.035 };
            }
            if cloth {
                // Верх белья уходит в складку глубже кожи, иначе у края торчали бы его клочки.
                r -= at(&sink, s.bin) * (1.0 - ramp(0.0, 0.06, (place - now).abs().min(place))) * ramp(0.0, 0.12, up);
            }
            let mut height = along(&sacks, s.bin, |s| s.at(place)).y;
            if cloth && up < own {
                // Под животом ткань за ним не повторяет, а натянута прямо от верха бедра до своего пояса.
                let rim = along(&sacks, s.bin, |s| s.at(now)) - Vec2::X * at(&sink, s.bin);
                // Начинается она там же, где кончается бедро, промятое животом (`press`).
                let (crease, thigh) = (along(&sacks, s.bin, |s| s.skin[0]), at(&wall, s.bin));
                let line = Vec2::new(thigh + (crease.x - thigh).min(0.0) * round * (1.0 - ramp(6.0, 9.0, s.bin)), crease.y).lerp(rim, up / own);
                (r, height) = (r + (line.x - r) * over, height + (line.y - height) * over);
            }
            let goal = Vec3::new(turned.x * r, height, AXIS + turned.y * r);
            points[s.index] = q.lerp(goal, at(&full, s.bin) * s.share * (1.0 - ramp(0.85, 1.0, up)));
            if !belted && s.bin < 11.0 && s.layer == Layer::Skin && heavy > 0.0 {
                bare.push((s.index, covered * s.share));
            }
            // Мягче всего то, что дальше всего от стенки тела: её проводим от складки прямо к рёбрам.
            let (base, top) = (Vec2::new(at(&wall, s.bin), along(&sacks, s.bin, |s| s.skin[0]).y), Vec2::new(along_ends(&ends, s.bin), ribs));
            let away = -(top - base).normalize_or(Vec2::Y).perp_dot(along(&sacks, s.bin, |s| s.at(place)) - base);
            let mine = at(&full, s.bin) * s.share;
            // Ткань, которая ушла под живот, лежит на бедре и вместе с ним не качается.
            let stays = if cloth && up < own { 1.0 - over } else { 1.0 };
            // Подпоясанная ткань не резиновая: внизу её держит ремень, вверху плечи, и живот под ней качается слабее.
            let sling = if belted { 0.40 } else { 1.0 };
            let loose = ramp(0.0, 1.1 * size, away) * mine * (1.0 - ramp(0.80, 1.0, up)) * stays * sling;
            let front = 1.0 - ramp(5.0, 8.5, s.bin);
            let tucked = if s.layer == Layer::Skin && !belted { over * (-covered).max(0.0) } else { 0.0 };
            let held = if belted { 0.0 } else { round * mine * if s.layer.tunic() { 1.0 } else { stays * ramp(0.0, 0.10, up) } };
            soft.push((s.index, Soft {
                held, held_dressed: held,
                pressed: round * mine * front * stays * (1.0 - tucked) * ramp(0.02, 0.15, up),
                loose, loose_dressed: DRESSED * loose, linen: matches!(s.layer, Layer::Shorts | Layer::Linen),
            }));
        }
        if !belted {
            // Подол без ремня свисает с живота: за ногами он не ходит, но нога его толкает.
            soft.extend(spots.iter().filter(|s| s.layer.tunic() && s.y <= at(&fold, s.bin)).map(|s| {
                let (mine, down) = (round * at(&full, s.bin) * s.share, ramp(at(&fold, s.bin), HEM, s.y));
                let loose = 0.5 * mine * (1.0 - 0.7 * down);
                (s.index, Soft { held: mine, held_dressed: mine, pressed: mine * (1.0 - ramp(5.0, 8.5, s.bin)), loose, loose_dressed: DRESSED * loose, linen: false })
            }));
        }
        let grown = (0..BINS).map(|k| here[k].max(on(&wider, k as f32, 0.5))).fold(0.0, f32::max);
        let build = Build { size, belt: place, stout: ramp(0.15, 0.50, grown), belted, hoop, loin, thigh, full, fold, ribs, rise: back(place), hem };
        if belted {
            self.tighten(&spots, points, &build);
        } else {
            self.flatten(points, &below, &fold, size, grown.max(round));
            self.press(points, &sacks, &fold, round * size);
            self.ease(points, &fold, &full);
            self.iron(points, ramp(52.0, 66.0, p.weight) * ramp(3.0, 13.0, p.age));
        }
        self.drape(&spots, points, &sacks, &build);
        self.span(&spots, points, belted.then_some(place), ramp(0.10, 0.45, on(&wider, 6.0, 3.8) / size));
        let belly = sacks[..4].iter().map(|s| s.apex().0.x).fold(0.0, f32::max) - self.neutral(0.0, 2.2);
        Waist { belly: belly.max(0.0), belt: place, belted, girth_cm, squeeze: vec![], bare, soft }
    }

    fn neutral(&self, bin: f32, y: f32) -> f32 {
        on(&self.neutral, bin, y)
    }

    fn neutral_at(&self, k: usize, y: f32) -> f32 {
        on(&self.neutral, k as f32, y)
    }

    /// Туника лежит на груди ровно, как толстая ткань, а тело под ней острее. Под одеждой его не видно, поэтому на груди, животе и
    /// боках поджимаем кожу под ткань: иначе вершина груди выглядывала бы сквозь неё. Без одежды тело остаётся своим.
    pub fn tuck(&self, points: &[Vec3], waist: &mut Waist, size: f32) {
        let flat = |q: Vec3| Vec3::new(q.x.atan2(q.z - AXIS), q.y, q.x.hypot(q.z - AXIS));
        let cloth: Vec<[Vec3; 3]> = self.bodice.iter().map(|t| t.map(|i| flat(points[i as usize]))).filter(|t| (t[0].x - t[1].x).abs().max((t[0].x - t[2].x).abs()) < 1.5).collect();
        // Треугольники разложены по клеткам: направление через 0,2 радиана, высота через 0,2. Перебирать всю тунику на каждую точку кожи
        // занимало треть времени всего пересчёта.
        const CELL: f32 = 0.2;
        let low = cloth.iter().flatten().fold(f32::MAX, |low, q| low.min(q.y));
        let cell = |q: Vec3| (((q.x + 3.2) / CELL) as usize, ((q.y - low) / CELL) as usize);
        let rows = cloth.iter().flatten().map(|q| cell(*q).1 + 1).max().unwrap_or(0);
        let mut cells: Vec<Vec<u16>> = vec![vec![]; 33 * rows];
        for (k, t) in cloth.iter().enumerate() {
            let (from, to) = (cell(t[0].min(t[1]).min(t[2])), cell(t[0].max(t[1]).max(t[2])));
            (from.0..=to.0).for_each(|a| (from.1..=to.1).for_each(|b| cells[a * rows + b].push(k as u16)));
        }
        // Насколько далеко от оси ткань в этом направлении и на этой высоте. Под свисающим животом она встречается дважды, снизу и
        // спереди, нужна передняя.
        let around = |q: Vec3| { let (a, b) = cell(q); if q.y < low || b >= rows { &[][..] } else { &cells[a * rows + b][..] } };
        let over = |q: Vec3| around(q).iter().map(|k| &cloth[*k as usize]).filter_map(|t| {
            let side = |a: Vec3, b: Vec3| (b.x - a.x) * (q.y - a.y) - (b.y - a.y) * (q.x - a.x);
            let (u, v, w) = (side(t[1], t[2]), side(t[2], t[0]), side(t[0], t[1]));
            let all = u + v + w;
            ((u >= 0.0 && v >= 0.0 && w >= 0.0 || u <= 0.0 && v <= 0.0 && w <= 0.0) && all.abs() > 1e-9).then(|| (u * t[0].z + v * t[1].z + w * t[2].z) / all)
        }).max_by(f32::total_cmp);
        let mut held: std::collections::BTreeMap<usize, Vec3> = waist.squeeze.drain(..).collect();
        for s in self.spots.iter().filter(|s| s.layer == Layer::Skin && s.share > 0.5 && (1.7..COLLAR + 0.2).contains(&s.y) && s.bin < 13.0) {
            let mut own = held.get(&s.index).copied().unwrap_or_default();
            // Складка между ремнём и свисающим животом: кожа уходит в неё глубже ткани, иначе снизу торчит её краешек.
            let tucked = ramp(0.10, 0.35, waist.belly) * ramp(waist.belt - 0.1, waist.belt + 0.1, s.y) * (1.0 - ramp(waist.belt + HALF + 0.15, waist.belt + HALF + 0.55, s.y));
            if waist.belted && s.bin < 11.0 && tucked > 0.0 {
                own += Vec3::new(-0.20 * s.sin, 0.09, -0.20 * s.cos) * tucked * size;
                held.insert(s.index, own);
            }
            let q = flat(points[s.index] + own);
            if let Some(far) = over(q) {
                let deep = (far - 0.08 * size - q.z).clamp(-1.0, 0.0) * s.share;
                held.insert(s.index, own + Vec3::new(q.x.sin(), 0.0, q.x.cos()) * deep);
            }
        }
        waist.squeeze = held.into_iter().collect();
    }

    /// Затягивает ремень: под ним ткань и тело лежат ровной полосой, выше и ниже выпирают.
    fn tighten(&self, spots: &[Spot], points: &mut [Vec3], b: &Build) {
        for s in spots.iter().filter(|s| s.y > -1.2 && s.y < b.belt + HALF + 1.5) {
            let q = points[s.index];
            let out = q.x * s.sin + (q.z - AXIS) * s.cos;
            let hoop = at(&b.hoop, s.bin);
            let away = (s.y - b.belt).abs() - HALF;
            let level = b.belt + (s.y - b.belt) * b.size + b.rise;
            let (r, y) = if away <= 0.0 {
                (if s.layer.tunic() { hoop } else { out.min(hoop - 0.03 * b.size) }, level)
            } else if s.y > b.belt {
                let sack = at(&b.full, s.bin);
                // Ткань выходит из-под ремня вровень с ним и только выше ложится на тело: иначе над ремнём была бы канавка.
                let from_belt = if s.layer.tunic() { hoop + (out - hoop) * ramp(0.0, 0.9, away) } else { out };
                (out.min(hoop + (1.4 + 8.0 * sack) * away * b.size).max(from_belt.min(hoop)), q.y + (level - q.y) * (1.0 - ramp(0.0, 1.5, away)) * (1.0 - sack))
            } else {
                (out.min(self.trousers(s, b, out, away)), q.y + (level - q.y) * (1.0 - ramp(0.0, 1.4, away)))
            };
            points[s.index] = Vec3::new(q.x + s.sin * (r - out) * s.share, q.y + (y - q.y) * s.share, q.z + s.cos * (r - out) * s.share);
        }
    }

    /// Низ живота под ремнём прижат штанами: у ремня он не шире поясницы, а к паху сходит на бёдра.
    fn trousers(&self, s: &Spot, b: &Build, out: f32, away: f32) -> f32 {
        let loose = b.size * (s.radius - self.neutral(s.bin, s.y)).clamp(0.0, 0.5);
        let (loin, thigh) = (at(&b.loin, s.bin), at(&b.thigh, s.bin).max(0.0));
        let grown = loin + (thigh - loin).min(0.0) * ramp(0.0, 1.5, away);
        let flat = self.neutral(s.bin, s.y) + loose + grown + 0.02 * b.size;
        let front = b.stout * (1.0 - ramp(0.08, 0.40, b.belt - BELT)) * (1.0 - ramp(6.0, 9.0, s.bin)) * (1.0 - ramp(1.4, 2.4, away));
        (at(&b.hoop, s.bin) + 0.9 * away * b.size + loose).min(out + (flat - out).min(0.0) * front)
    }

    /// Живот лежит на бёдрах и проминает их под собой: иначе его круглый низ утонул бы в ногах, а сбоку сходился углом.
    fn press(&self, points: &mut [Vec3], sacks: &[Sack], fold: &Ring, strength: f32) {
        // Складка и самая низкая точка живота в каждом направлении.
        let crease: [Vec2; BINS] = std::array::from_fn(|k| sacks[k].skin[0]);
        let bottom: [Vec2; BINS] = std::array::from_fn(|k| sacks[k].skin.iter().copied().min_by(|a, b| a.y.total_cmp(&b.y)).expect("точки есть"));
        let between = |ring: &[Vec2; BINS], bin: f32| { let k = (bin as usize).min(BINS - 2); ring[k].lerp(ring[k + 1], bin - k as f32) };
        for s in self.spots.iter().filter(|s| s.y > -1.6 && s.y <= at(fold, s.bin) && s.bin < 9.0) {
            let q = points[s.index];
            let out = q.x * s.sin + (q.z - AXIS) * s.cos;
            let (crease, bottom) = (between(&crease, s.bin), between(&bottom, s.bin));
            let room = if q.y > bottom.y {
                bottom.x + (crease.x - bottom.x) * ((q.y - bottom.y) / (crease.y - bottom.y).max(0.05)).min(1.0)
            } else {
                bottom.x + 1.2 * (bottom.y - q.y)
            };
            let gap = if s.layer == Layer::Skin { 0.10 } else { 0.03 };
            let change = (room - gap - out).clamp(-0.6, 0.0) * strength * (1.0 - ramp(6.0, 9.0, s.bin)) * s.share;
            points[s.index] = inward(q, change / out.max(0.2));
        }
    }

    /// Ряды сетки идут ровно, а складка под животом косая: к бокам она поднимается. На границе живота и бедра кожа
    /// ложилась бы ступеньками и зубцами, поэтому вдоль складки её разглаживаем: выходит мягкая ложбинка.
    fn ease(&self, points: &mut [Vec3], fold: &Ring, full: &Ring) {
        let near: Vec<(usize, f32, &[u32])> = self.web.iter().filter_map(|(k, near)| {
            let s = &self.spots[*k as usize];
            let free = (1.0 - ramp(0.15, 0.50, (s.y - at(fold, s.bin)).abs())) * at(full, s.bin) * s.share;
            (free > 0.01).then_some((s.index, 0.6 * free, near.as_slice()))
        }).collect();
        for _ in 0..8 {
            let shift: Vec<Vec3> = near.iter().map(|(i, free, near)| {
                (near.iter().map(|k| points[self.spots[*k as usize].index]).sum::<Vec3>() / near.len() as f32 - points[*i]) * *free
            }).collect();
            near.iter().zip(shift).for_each(|((i, ..), d)| points[*i] += d);
        }
    }

    /// Кожа у полных на пояснице и боках собиралась поперечной гармошкой: там жир из заготовки лёг на короткую поясницу. Разглаживаем
    /// мелкие складки, а крупную форму оставляем (Таубин).
    /// `amount` от 0 до 1: больше единицы нельзя, сглаживание раскачается.
    fn iron(&self, points: &mut [Vec3], amount: f32) {
        debug_assert!(amount <= 1.0);
        if amount <= 0.0 { return; }
        let index = |k: u32| self.spots[k as usize].index;
        for step in 0..36 {
            let k = amount * if step % 2 == 0 { 0.55 } else { -0.57 };
            let shift: Vec<Vec3> = self.loose.iter().map(|(p, free, near)| (near.iter().map(|n| points[index(*n)]).sum::<Vec3>() / near.len() as f32 - points[index(*p)]) * k * *free).collect();
            self.loose.iter().zip(shift).for_each(|((p, ..), d)| points[index(*p)] += d);
        }
    }

    /// Под складкой в паху тело не толще бёдер: весь живот уже лежит в мешке над ней.
    fn flatten(&self, points: &mut [Vec3], below: &Ring, fold: &Ring, size: f32, strength: f32) {
        for s in self.spots.iter().filter(|s| s.y > -1.2 && s.y <= at(fold, s.bin)) {
            let q = points[s.index];
            let out = q.x * s.sin + (q.z - AXIS) * s.cos;
            let loose = size * (s.radius - self.neutral(s.bin, s.y)).clamp(0.0, 0.5);
            let flat = self.neutral(s.bin, s.y) + loose + at(below, s.bin);
            let change = (flat - out).min(0.0) * (1.0 - ramp(6.0, 9.0, s.bin)) * (1.0 - ramp(0.4, 1.2, -s.y)) * strength * s.share;
            points[s.index] = inward(q, change / out.max(0.2));
        }
    }

    /// Туника падает отвесно с самого широкого места: под живот и под ягодицы ткань не затекает.
    /// Без ремня она висит так от самого живота, с ремнём от ремня. Край подола ровный.
    fn drape(&self, spots: &[Spot], points: &mut [Vec3], sacks: &[Sack], b: &Build) {
        let belt = if b.belted { b.belt } else { BELT };
        let wider = self.wider(points);
        // Самое широкое место от ремня до этой высоты: у этого тела и у нейтрального.
        let widest = |value: &dyn Fn(usize, usize) -> f32| -> Wrap {
            let mut out = [[0.0; ROWS]; BINS];
            let mut far = [0.0f32; BINS];
            for r in (0..ROWS).rev().filter(|r| LOW + STEP * (*r as f32) < belt - HALF + STEP) {
                far = std::array::from_fn(|k| far[k].max(value(k, r)));
                let even = smooth(smooth(far));
                (0..BINS).for_each(|k| out[k][r] = even[k]);
            }
            out
        };
        let (body, still) = (widest(&|k, r| self.neutral[k][r] + wider[k][r]), widest(&|k, r| self.neutral[k][r]));
        // Подол нигде не уже тела под ним, даже на крутых ягодицах.
        let far = |i: u32| { let s = &self.spots[i as usize]; let q = points[s.index]; q.x * s.sin + (q.z - AXIS) * s.cos };
        let peak: Wrap = std::array::from_fn(|k| std::array::from_fn(|r| self.near[k * ROWS + r].iter().map(|(i, _)| far(*i)).fold(0.0, f32::max)));
        // От самой выпуклой точки ягодиц подол падает отвесно.
        let rump = widest(&|k, r| peak[k][r]);
        for s in spots.iter().filter(|s| s.layer.tunic()) {
            let q = points[s.index];
            let out = q.x * s.sin + (q.z - AXIS) * s.cos;
            let mut goal = Vec2::new(out, q.y);
            if s.layer == Layer::Skirt {
                let own = ramp(belt - HALF + 0.05, belt - HALF - 0.35, s.y) * if b.belted { 1.0 } else { 1.0 - at(&b.full, s.bin) };
                goal.x += (on(&peak, s.bin, s.y) - goal.x).max(0.0) * own;
            }
            if s.layer == Layer::Skirt && s.y < belt - HALF {
                let waist = belt - HALF * b.size + b.rise;
                let even = waist + (b.hem - waist) * (belt - HALF - s.y) / (belt - HALF - HEM);
                // Где ткань ещё лежит на животе, высоту задаёт он.
                goal.y += (even - goal.y) * if b.belted { 1.0 } else { (1.0 - at(&b.full, s.bin)) * ramp(belt - HALF, 0.4, s.y) };
            }
            if s.y < belt - HALF {
                // Припуск выкройки тот же, что у нейтральной туники, а на маленьком теле меньше.
                let (body, still) = (on(&body, s.bin, s.y), on(&still, s.bin, s.y));
                // Подол от талии расширяется к бёдрам и ниже уже не сужается: ткань падает.
                let falls = if s.layer == Layer::Skirt { b.stout.max(ramp(0.10, 0.35, b.belt - BELT)) } else { b.stout };
                goal.x += (body + (s.radius - still) * b.size - goal.x).max(0.0) * falls;
                if s.layer == Layer::Skirt {
                    goal.x += (on(&rump, s.bin, s.y) + 0.05 * b.size - goal.x).max(0.0) * falls * ramp(10.0, 13.5, s.bin);
                }
                // Подол падает от самого ремня: если он уйдёт внутрь, ремень повиснет отдельно, и будет видна его изнанка.
                if b.belted && s.layer == Layer::Skirt {
                    goal.x = goal.x.max(at(&b.hoop, s.bin) - 0.02 * b.size);
                }
            }
            if !b.belted {
                // Доля пути от самого выпуклого места до подола: сколько ткани ниже него.
                let (apex, up) = (along(sacks, s.bin, |s| s.apex().0), along(sacks, s.bin, |s| s.apex().1));
                let stretch = stretching(along(sacks, s.bin, |s| s.area));
                let fold = at(&b.fold, s.bin);
                let from = fold + up.powf(1.0 / stretch) * (b.ribs - fold);
                if s.y < from {
                    let down = (from - s.y) / (from - HEM);
                    let fall = Vec2::new((apex.x + 0.03) * (1.0 - 0.05 * down), apex.y + (b.hem - apex.y) * down);
                    let part = at(&b.full, s.bin);
                    // Сдвигаем от того места на животе, где ткань лежала бы: тогда в точке отрыва нет скачка.
                    let here = if s.y > fold { along(sacks, s.bin, |k| k.at(((s.y - fold) / (b.ribs - fold)).powf(stretch))).y } else { goal.y };
                    goal.x += (fall.x - goal.x).max(0.0) * part * ramp(from, from - 0.4, s.y);
                    goal.y += (fall.y - here) * part;
                }
            }
            // То, что ушло под подол, прижато к телу: сквозь подол оно не видно.
            let under = b.size * match (s.layer, b.belted) {
                (Layer::Tunic, true) => 0.08 * (1.0 - ramp(belt - HALF, belt + 0.1, s.y)),
                (Layer::Tunic, false) => 0.05 * (1.0 - ramp(0.8, belt, s.y)),
                _ => 0.0,
            };
            // Под животом ткань расходится лучами: иначе точки по обе стороны паховой складки перепутались бы.
            let above = s.y - at(&b.fold, s.bin);
            let (away, straight) = (goal.x - under - out, if b.belted { 0.0 } else { at(&b.full, s.bin) * ramp(0.8, 0.4, above) });
            let along = Vec3::new(q.x + s.sin * away, goal.y, q.z + s.cos * away);
            let ray = Vec3::new(s.sin * (goal.x - under), goal.y, AXIS + s.cos * (goal.x - under));
            points[s.index] = q.lerp(along.lerp(ray, straight), s.share);
        }
    }

    /// Туника спереди натянута между выпуклыми местами: от груди падает на живот или прямо к ремню, а между
    /// грудями лежит ровно. Под грудь и в складки она не заходит: это ткань, а не вторая кожа. На боках и спине
    /// она идёт по талии, иначе над ремнём нависал бы уступ. `stout`: у полных грудь заходит и на бок.
    fn span(&self, spots: &[Spot], points: &mut [Vec3], belted: Option<f32>, stout: f32) {
        let out = self.wrap(|s| points[s.index].x * s.sin + (points[s.index].z - AXIS) * s.cos);
        let up = self.wrap(|s| points[s.index].y);
        // Снизу ткань держит ремень, а без него сам живот.
        let (start, low) = belted.map_or((2.3, 2.4), |belt| (belt + HALF, belt + HALF + 0.05));
        let first = ((start - LOW) / STEP).ceil() as usize;
        let mut far = out;
        let mut down = [[0.0f32; ROWS]; BINS];
        for k in 0..BINS {
            let path: Vec<Vec2> = (first..ROWS).rev().map(|r| Vec2::new(out[k][r], up[k][r])).collect();
            // Идём сверху вниз и оставляем только те места, на которых ткань лежит.
            let mut touch: Vec<usize> = vec![];
            for i in 0..path.len() {
                while touch.len() > 1 {
                    let (a, b) = (path[touch[touch.len() - 2]], path[touch[touch.len() - 1]]);
                    if (b - a).perp_dot(path[i] - b) <= 0.0 { break; }
                    touch.pop();
                }
                touch.push(i);
            }
            for pair in touch.windows(2) {
                let long = |to: usize| (pair[0]..to).map(|i| path[i].distance(path[i + 1])).sum::<f32>();
                let whole = long(pair[1]).max(1e-4);
                for i in pair[0]..=pair[1] {
                    let to = path[pair[0]].lerp(path[pair[1]], long(i) / whole) - path[i];
                    (far[k][ROWS - 1 - i], down[k][ROWS - 1 - i]) = (path[i].x + to.x, to.y);
                }
            }
        }
        for r in first..ROWS {
            let flat = taut(std::array::from_fn(|k| far[k][r]));
            let more = smooth(smooth(std::array::from_fn(|k| (flat[k] - out[k][r]).max(0.0))));
            let lower = smooth(smooth(std::array::from_fn(|k| down[k][r])));
            let front = |k: usize| 1.0 - ramp(5.0 + 2.5 * stout, 8.0 + 2.5 * stout, k as f32);
            (0..BINS).for_each(|k| (far[k][r], down[k][r]) = (more[k] * front(k), lower[k] * front(k)));
        }
        for s in spots.iter().filter(|s| s.layer == Layer::Tunic && s.y > low) {
            let part = s.share * ramp(low, low + 0.35, s.y);
            let r = on(&far, s.bin, s.y) * part;
            points[s.index] += Vec3::new(s.sin * r, on(&down, s.bin, s.y) * part, s.cos * r);
        }
    }

    /// Ткань ниже пояса висит отвесно и в позе: таз наклонён, ноги расставлены, а подол тянет только
    /// его вес. Сквозь бёдра он не проходит. Сдвигаем точки так, чтобы кости поставили их куда надо.
    /// `scale` здесь и у ремня: рост тела и размер человека вместе.
    pub fn hang(&self, model: &Model, bones: &[Mat4], points: &mut [Vec3], scale: f32, belted: bool, soft: &[Soft]) {
        let pelvis = bones[model.bone_index("pelvis")];
        let band = || self.spots.iter().filter(|s| s.layer.tunic() && s.share > 0.9 && (s.y - BELT).abs() < HALF);
        let level = band().map(|s| points[s.index].y - (s.y - BELT) * scale).sum::<f32>() / band().count().max(1) as f32;
        let thighs: Vec<Vec3> = self.spots.iter().filter(|s| s.layer == Layer::Trousers && (HEM - 0.5..BELT - HALF).contains(&s.y) && s.bin < 9.0)
            .map(|s| pose::hold(model, bones, s.index, soft[s.index].held).transform_point3(points[s.index])).collect();
        for s in self.spots.iter().filter(|s| s.layer == Layer::Skirt || !belted && s.layer == Layer::Tunic && s.y < BELT + HALF) {
            let p = points[s.index];
            // Откуда висит: спереди и с боков от пояса, сзади от ягодиц.
            let from = level - (HALF + 0.55 * ramp(9.0, 13.0, s.bin)) * scale;
            let from = Vec3::new(p.x, p.y.max(from), p.z);
            let shift = pelvis.transform_point3(from) - from;
            // Край подола ровный: наклон таза ткань поглощает, пока падает.
            let down = ramp(BELT - HALF, HEM, s.y);
            let hung = p + Vec3::new(shift.x, shift.y * (1.0 - down), shift.z);
            let own = pose::hold(model, bones, s.index, soft[s.index].held);
            let legs = own.transform_point3(p);
            let out = Vec3::new(s.sin, 0.0, s.cos);
            let mut goal = hung + out * (legs - hung).dot(out).max(0.0) * ramp(5.0, 8.0, s.bin);
            // У сутулого ноги согнуты, и бёдра выходят вперёд: ткань лежит на них, а не пропускает их сквозь себя.
            // Под самым ремнём ткань прижата, там её толкать нельзя: закрыла бы ремень.
            goal += out * ramp(BELT - HALF - 0.05, BELT - HALF - 0.60, s.y) * thighs.iter().map(|t| {
                let from = *t - goal;
                let deep = from.dot(out);
                let near = ramp(0.60 * scale, 0.28 * scale, (from - out * deep).length());
                (deep + 0.07 * scale).min(0.8 * scale) * near
            }).fold(0.0, f32::max);
            points[s.index] = own.inverse().transform_point3(goal);
        }
    }

    /// Точки кожи и белья на туловище и верхе бёдер.
    pub fn body(&self) -> impl Iterator<Item = usize> + '_ {
        self.spots.iter().filter(|s| matches!(s.layer, Layer::Skin | Layer::Shorts)).map(|s| s.index)
    }

    /// Ремень поверх готовой туники: натянутая петля вокруг неё, ровная и одной ширины.
    pub fn strap(&self, points: &[Vec3], scale: f32) -> Strap {
        // Только ткань под самим ремнём: ряд над ним у полных уже выпирает с животом, и ремень отстал бы спереди.
        let band: Vec<&Spot> = self.spots.iter().filter(|s| s.layer.tunic() && s.share > 0.9 && (s.y - BELT).abs() < HALF + 0.02).collect();
        let level = band.iter().map(|s| points[s.index].y - (s.y - BELT) * scale).sum::<f32>() / band.len() as f32;
        let line = hull(band.iter().map(|s| Vec2::new(points[s.index].x, points[s.index].z)).collect());
        let length = perimeter(&line);
        // Обходим петлю от позвоночника: тогда пряжка приходится ровно на середину живота.
        let n = line.len();
        let back = (0..n).filter(|&k| line[k].x * line[(k + 1) % n].x <= 0.0).min_by(|a, b| line[*a].y.total_cmp(&line[*b].y)).unwrap_or(0);
        let (a, b) = (line[back], line[(back + 1) % n]);
        let first = a.lerp(b, if (a.x - b.x).abs() > 1e-5 { a.x / (a.x - b.x) } else { 0.5 });
        let path: Vec<Vec2> = std::iter::once(first).chain((1..=n).map(|k| line[(back + k) % n])).chain([first]).collect();
        let walk = |mut distance: f32| {
            for w in path.windows(2) {
                let d = w[0].distance(w[1]);
                if distance <= d {
                    return w[0].lerp(w[1], distance / d.max(1e-6));
                }
                distance -= d;
            }
            first
        };
        let stations: Vec<Vec2> = (0..=LINKS).map(|k| walk(length * k as f32 / LINKS as f32)).collect();
        let (gap, thick, half) = (0.015 * scale, 0.035 * scale, HALF * scale);
        let mut strap = Strap { points: vec![], normals: vec![], along: vec![] };
        for k in 0..=LINKS {
            let (before, after) = (stations[if k == 0 { LINKS - 1 } else { k - 1 }], stations[if k == LINKS { 1 } else { k + 1 }]);
            let along = (after - before).normalize_or(Vec2::X);
            let mut out = Vec2::new(along.y, -along.x);
            if out.dot(stations[k] - Vec2::new(0.0, AXIS * scale)) < 0.0 {
                out = -out;
            }
            let u = length * (k as f32 / LINKS as f32 - 0.5);
            let mut add = |far: f32, v: f32, normal: Vec3| {
                let at = stations[k] + out * far;
                strap.points.push(Vec3::new(at.x, level + v, at.y));
                strap.normals.push(normal);
                strap.along.push(Vec3::new(u, v, 0.0) / scale);
            };
            let face = Vec3::new(out.x, 0.0, out.y);
            add(gap + thick, half, face);
            add(gap + thick, -half, face);
            for side in [1.0, -1.0] {                                          // верхний и нижний торцы
                add(gap + thick, half * side, Vec3::Y * side);
                add(-gap, half * side, Vec3::Y * side);
            }
        }
        strap
    }
}

/// Треугольники ремня: лицо и два торца между соседними звеньями.
pub fn strap_triangles() -> Vec<u16> {
    (0..LINKS as u16).flat_map(|k| [0u16, 2, 4].into_iter().flat_map(move |face| {
        let (a, b) = (k * 6 + face, (k + 1) * 6 + face);
        [a, a + 1, b + 1, a, b + 1, b]
    })).collect()
}

/// Радиус у рёбер между двумя соседними направлениями.
fn along_ends(ends: &Ends, bin: f32) -> f32 {
    let k = (bin as usize).min(BINS - 2);
    ends[k].x + (ends[k + 1].x - ends[k].x) * (bin - k as f32)
}

/// Сдвигает складку так, чтобы низ большого живота спереди был круглым: дугой окружности от бедра до бедра,
/// без волн и острого угла посередине. Таз с большим животом наклонён вперёд, это учитываем сразу.
fn level_out(fold: &mut Ring, sacks: &[Sack], round: f32, flat: f32) {
    let belly = sacks[..4].iter().map(|s| s.apex().0.x).fold(0.0, f32::max) - flat;
    let (sin, cos) = pose::pelvis_tilt(belly).sin_cos();
    // Самая низкая точка в этом направлении: в сторону, по высоте и вперёд.
    let seen = |k: usize| {
        let low = sacks[k].skin.iter().copied().min_by(|a, b| a.y.total_cmp(&b.y)).expect("точки есть");
        let (side, ahead) = (k as f32 * 10.0).to_radians().sin_cos();
        Vec3::new(low.x * side, low.y * cos - low.x * ahead * sin, low.x * ahead)
    };
    let half = (0..10).map(|k| sacks[k].apex().0.x * (k as f32 * 10.0).to_radians().sin()).fold(0.1, f32::max);
    let radius = 1.2 * half;
    let middle = seen(0);
    // Дно чаши под серединой живота, а не у переднего края: иначе спереди низ был бы дугой, а сбоку сходился бы углом.
    let bowl = |at: Vec3| {
        let far = (at.x * at.x + (at.z - 0.55 * middle.z).powi(2)).min(0.94 * radius * radius);
        radius - (radius * radius - far).sqrt()
    };
    for (k, fold) in fold.iter_mut().enumerate().take(BINS).skip(1) {
        let at = seen(k.min(9));
        *fold += (middle.y + bowl(at) - bowl(middle) - at.y).clamp(-0.6, 0.6) * round;
    }
}

/// Внизу большого живота кожа растянута сильнее: доля высоты возводится в эту степень.
fn stretching(area: f32) -> f32 {
    1.0 - 0.45 * ramp(0.05, 0.25, area)
}

/// Как кожа держит живот.
#[derive(Clone, Copy)]
struct Skin {
    /// Тугость: чем меньше, тем ниже живот висит.
    firm: f32,
    /// Объём, начиная с которого живот тянет кожу вниз, и насколько сильно.
    usual: f32,
    weight: f32,
    /// Запас кожи: живот такой площади она держала бы без растяжения.
    slack: f32,
}

/// Живот в одном направлении: точки кожи от складки до рёбер. x это расстояние от оси.
struct Sack {
    skin: [Vec2; POINTS],
    /// Площадь живота в долях квадрата его высоты.
    area: f32,
}

impl Sack {
    /// Живот такого объёма между складкой и рёбрами. Ниже `floor` он не опускается.
    fn new(shapes: &Sacks, fold: Vec2, ribs: Vec2, volume: f32, skin: Skin, floor: f32) -> Sack {
        let hanging = Self::filled(shapes, fold, ribs, volume, skin);
        if hanging.lowest() >= floor {
            return hanging;
        }
        let (mut low, mut high) = (skin.firm, 1.6);
        for _ in 0..7 {
            let middle = 0.5 * (low + high);
            if Self::filled(shapes, fold, ribs, volume, Skin { firm: middle, ..skin }).lowest() < floor { low = middle } else { high = middle }
        }
        Self::filled(shapes, fold, ribs, volume, Skin { firm: high, ..skin })
    }

    /// Наполняет кожу такой тугости до нужного объёма.
    fn filled(shapes: &Sacks, fold: Vec2, ribs: Vec2, volume: f32, skin: Skin) -> Sack {
        let height = (ribs.y - fold.y).max(0.5);
        let build = |area: f32| {
            // Чем больше живот, тем он тяжелее, а кожа та же: крупный оттянут вниз и у молодого.
            let firm = (skin.firm - skin.weight * (area * height * height - skin.usual).max(0.0)).max(-0.35);
            // Кожи больше, чем нужно такому животу: форма как у большого, но сам он тоньше, это фартук.
            // Совсем тонкому животу висеть нечем.
            let whole = area.max(skin.slack * ramp(0.01, 0.04, area));
            let thin = area / whole.max(1e-6);
            shapes.at(whole, firm).map(|q| Vec2::new(fold.x + (ribs.x - fold.x) * q.y.clamp(0.0, 1.0) + height * thin * q.x.max(-0.01), fold.y + height * q.y))
        };
        let flat = wedge(&[fold, ribs]);
        // Чем дальше от оси, тем шире клин, поэтому нужную площадь ищем делением пополам.
        let (mut low, mut high) = (0.0, 0.95);
        for _ in 0..9 {
            let middle = 0.5 * (low + high);
            if wedge(&build(middle)) - flat < volume { low = middle } else { high = middle }
        }
        Sack { skin: build(low), area: low }
    }

    fn lowest(&self) -> f32 {
        self.skin.iter().map(|q| q.y).fold(f32::MAX, f32::min)
    }

    fn at(&self, up: f32) -> Vec2 {
        let x = up.clamp(0.0, 0.9999) * (POINTS - 1) as f32;
        self.skin[x as usize].lerp(self.skin[x as usize + 1], x.fract())
    }

    /// Самое выпуклое место и его доля от складки до рёбер.
    fn apex(&self) -> (Vec2, f32) {
        let k = (0..POINTS).max_by(|a, b| self.skin[*a].x.total_cmp(&self.skin[*b].x)).expect("точки есть");
        (self.skin[k], k as f32 / (POINTS - 1) as f32)
    }

    /// Где кожа, если идти от рёбер вниз, опускается до этой высоты.
    fn crossing(&self, y: f32) -> f32 {
        let k = (0..POINTS - 1).rev().find(|k| self.skin[*k].y <= y).unwrap_or(0);
        let (a, b) = (self.skin[k].y, self.skin[k + 1].y);
        (k as f32 + ((y - a) / (b - a).max(1e-4)).clamp(0.0, 1.0)) / (POINTS - 1) as f32
    }
}

/// Что-то о животе между двумя соседними направлениями.
fn along<T: std::ops::Add<Output = T> + std::ops::Mul<f32, Output = T>>(sacks: &[Sack], bin: f32, what: impl Fn(&Sack) -> T) -> T {
    let k = (bin as usize).min(BINS - 2);
    let share = bin - k as f32;
    what(&sacks[k]) * (1.0 - share) + what(&sacks[k + 1]) * share
}

/// Насколько далеко от оси лежит ткань, обёрнутая вокруг такого тела: через впадины она идёт прямо. Тело
/// справа и слева одинаковое.
fn taut(ring: Ring) -> Ring {
    let step = 10f32.to_radians();
    let side = |k: i32| ring[k.unsigned_abs() as usize];
    std::array::from_fn(|k| {
        let k = k as i32;
        let mut far = side(k);
        for i in (k - 8).max(1 - BINS as i32)..k {
            for j in k + 1..=(k + 8).min(BINS as i32 - 1) {
                let (a, b, before, after) = (side(i), side(j), (k - i) as f32 * step, (j - k) as f32 * step);
                if j - i < 18 {
                    far = far.max(a * b * (before + after).sin() / (a * before.sin() + b * after.sin()));
                }
            }
        }
        far
    })
}

/// Выпуклая оболочка: по ней ложится всё натянутое.
pub(crate) fn hull(mut points: Vec<Vec2>) -> Vec<Vec2> {
    points.sort_by(|a, b| (a.x, a.y).partial_cmp(&(b.x, b.y)).expect("точки конечные"));
    points.dedup();
    let half = |points: &mut dyn Iterator<Item = &Vec2>| {
        let mut out: Vec<Vec2> = vec![];
        for p in points {
            while out.len() > 1 && (out[out.len() - 1] - out[out.len() - 2]).perp_dot(*p - out[out.len() - 1]) <= 0.0 {
                out.pop();
            }
            out.push(*p);
        }
        out.pop();
        out
    };
    let mut out = half(&mut points.iter());
    out.extend(half(&mut points.iter().rev()));
    out
}

pub(crate) fn perimeter(line: &[Vec2]) -> f32 {
    (0..line.len()).map(|k| line[k].distance(line[(k + 1) % line.len()])).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::Shape;

    fn person(sex: Sex, age: f32, weight: f32, belly: f32) -> Person {
        let mut p = Person { sex, age, weight, ..Default::default() };
        p.set(Slider::Belly, belly);
        p
    }

    /// Люди с ремнём: от худого ребёнка до полного старика.
    fn belted() -> Vec<Person> {
        let mut all = vec![person(Sex::Male, 9.0, 30.0, 50.0), person(Sex::Female, 12.0, 90.0, 60.0)];
        for sex in [Sex::Male, Sex::Female] {
            for (age, weight, belly) in [(25.0, 5.0, 50.0), (30.0, 60.0, 90.0), (45.0, 80.0, 96.0), (70.0, 78.0, 96.0), (90.0, 50.0, 70.0)] {
                all.push(person(sex, age, weight, belly));
            }
        }
        all
    }

    #[test]
    fn the_belt_is_a_level_loop_and_its_pattern_never_stretches() {
        let model = Model::load();
        for p in belted() {
            let shape = Shape::new(&model, &p);
            let strap = shape.strap.as_ref().expect("ремень есть");
            let (first, half) = (strap.points[0].y, (strap.points[0].y - strap.points[1].y) / 2.0);
            for (link, at) in strap.points.chunks(6).zip(strap.along.chunks(6)) {
                assert!((link[0].y - first).abs() < 1e-3 && (link[0].y - link[1].y - 2.0 * half).abs() < 1e-3, "ремень не ровный");
                assert!((at[0].y - strap.along[0].y).abs() < 1e-4);
            }
            // Вдоль и поперёк рисунок одного масштаба, снаружи он длиннее только на толщину кожи.
            let size = half / strap.along[0].y;
            for (link, at) in strap.points.chunks(6).collect::<Vec<_>>().windows(2).zip(strap.along.chunks(6).collect::<Vec<_>>().windows(2)) {
                let (real, drawn) = (link[0][5].distance(link[1][5]), (at[1][5].x - at[0][5].x) * size);
                assert!((real / drawn - 1.0).abs() < 0.12, "рисунок растянут в {:.2} раза у {:?} {} лет", real / drawn, p.sex, p.age);
            }
        }
    }

    /// Ремень носят на самом узком месте талии. У кого большой живот, у того он под животом, не выше пупка. Между ними без скачков.
    #[test]
    fn the_belt_sits_on_the_narrowest_waist_and_slips_under_a_big_belly() {
        let model = Model::load();
        let place = |p: &Person| {
            let shape = Shape::new(&model, p);
            let side = |y: f32| { let near: Vec<f32> = model.torso.spots.iter().filter(|s| s.layer == Layer::Skin && s.share > 0.9 && (s.bin - 9.0).abs() < 1.6 && (s.y - y).abs() < 0.14).map(|s| shape.points[s.index].x.abs()).collect(); near.iter().sum::<f32>() / near.len() as f32 };
            let least = (0..12).map(|k| side(1.95 + 0.06 * k as f32)).fold(f32::MAX, f32::min);
            let mut points = shape.points.clone();
            let belt = model.torso.arrange(p, &mut points, 1.0, true).belt;
            (belt, side(belt) / least)
        };
        for (sex, age, weight) in [(Sex::Male, 28.0, 45.0), (Sex::Female, 28.0, 45.0), (Sex::Male, 60.0, 35.0), (Sex::Female, 45.0, 60.0)] {
            let (belt, wider) = place(&person(sex, age, weight, 50.0));
            assert!(belt > NAVEL - 0.02 && wider < 1.05, "{sex:?} {age} лет: ремень на высоте {belt:.2}, тело там в {wider:.2} раза шире талии");
        }
        for sex in [Sex::Male, Sex::Female] {
            let row: Vec<f32> = (0..=20).map(|k| place(&person(sex, 45.0, 78.0, 5.0 * k as f32)).0).collect();
            assert!(row[20] < BELT + 0.06, "{sex:?}: под большим животом ремень на высоте {:.2}", row[20]);
            assert!(row.windows(2).all(|w| (w[0] - w[1]).abs() < 0.24), "{sex:?}: ремень скачет {row:.2?}");
        }
    }

    #[test]
    fn a_belly_lengthens_the_belt() {
        let model = Model::load();
        for sex in [Sex::Male, Sex::Female] {
            let girth = |belly: f32| Shape::new(&model, &person(sex, 45.0, 72.0, belly)).girth_cm;
            assert!((2.0..40.0).contains(&(girth(100.0) - girth(5.0))), "{sex:?}: обхват {:.0} и {:.0}", girth(5.0), girth(100.0));
        }
    }

    #[test]
    fn clothes_follow_the_body_and_never_shape_it() {
        let model = Model::load();
        let skin = || model.torso.spots.iter().filter(|s| s.layer == Layer::Skin);
        // Стройного человека одевание не трогает вовсе: под ремнём кожа может проскользить, но форма та же, что без него. Сзади не меряем:
        // у щели между ягодицами радиус по рядам неточен.
        let shape = |points: &[Vec3]| { let body = model.torso.surface(points); (0..14).flat_map(|k| (0..24).map(|r| body.radius(k as f32, 1.0 + 0.1 * r as f32)).collect::<Vec<f32>>()).collect::<Vec<f32>>() };
        for sex in [Sex::Male, Sex::Female] {
            let p = person(sex, 30.0, 30.0, 50.0);
            let mut points = crate::shape::young_face(&model, &p);
            let waist = model.torso.settle(&p, &mut points, 1.0);
            let bare = shape(&points);
            waist.squeeze.iter().for_each(|(i, d)| points[*i] += *d);
            let (moved, place) = shape(&points).iter().zip(&bare).enumerate().map(|(i, (a, b))| ((a - b).abs(), i)).fold((0.0, 0), |far, d| if d.0 > far.0 { d } else { far });
            assert!(moved < 0.08, "{sex:?}: ремень изменил форму стройного на {:.1} мм в {}° на высоте {:.1}", moved * 100.0, place / 24 * 10, 1.0 + 0.1 * (place % 24) as f32);
        }
        // У полного нет перетяжки: там, где ремень, живот не уже, чем выше и ниже.
        for (age, weight, belly) in [(35.0, 80.0, 96.0), (70.0, 78.0, 96.0), (45.0, 66.0, 70.0)] {
            let p = person(Sex::Male, age, weight, belly);
            let mut points = Shape::new(&model, &p).points;
            let scale = points[model.joints + 2 * model.bone_index("pelvis")].y / 8.9;
            points.iter_mut().for_each(|q| *q /= scale);
            let front = |y: f32| {
                let near: Vec<f32> = skin().filter(|s| s.bin < 2.0 && (s.y - y).abs() < 0.13).map(|s| points[s.index].z).collect();
                near.iter().sum::<f32>() / near.len() as f32
            };
            let (above, here, below) = (front(BELT + 0.45), front(BELT), front(BELT - 0.45));
            assert!(here > above.min(below), "{age} лет: на месте ремня живот {here:.2}, выше {above:.2}, ниже {below:.2}");
        }
    }

    #[test]
    fn a_heavy_belly_lies_over_the_belt_and_cloth_stays_under_it() {
        let model = Model::load();
        let torso = &model.torso;
        let over = |p: &Person| {
            let shape = Shape::new(&model, p);
            let strap = shape.strap.as_ref().expect("ремень есть");
            let loop_: Vec<Vec2> = hull(strap.points.iter().map(|q| Vec2::new(q.x, q.z)).collect());
            for s in torso.spots.iter().filter(|s| s.layer.tunic() && s.share > 0.9 && (s.y - BELT).abs() < HALF + 0.01) {
                let q = Vec2::new(shape.points[s.index].x, shape.points[s.index].z);
                let out = (0..loop_.len()).map(|k| -(loop_[(k + 1) % loop_.len()] - loop_[k]).normalize_or_zero().perp_dot(q - loop_[k])).fold(f32::MIN, f32::max);
                assert!(out < 0.02, "ткань вылезла из-под ремня на {:.1} мм", out * 100.0);
            }
            let top = strap.points[0].y;
            let front = strap.points.iter().map(|q| q.z).fold(f32::MIN, f32::max);
            // Где ткань спереди выходит за ремень: ищем по рёбрам сетки, ряды точек для этого слишком редкие.
            let near: std::collections::HashSet<usize> = torso.spots.iter().filter(|s| s.layer == Layer::Tunic && s.y > BELT + HALF - 0.05 && s.y < RIBS && s.bin < 3.0).map(|s| s.index).collect();
            let shirt = model.part("shirt");
            let mut lowest = f32::MAX;
            for t in model.triangles[shirt.start as usize..shirt.end as usize].chunks_exact(3) {
                for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])].map(|(a, b)| (a as usize, b as usize)) {
                    if near.contains(&a) && near.contains(&b) {
                        let (a, b) = (shape.points[a], shape.points[b]);
                        if (a.z > front) != (b.z > front) {
                            lowest = lowest.min(a.y + (b.y - a.y) * (front - a.z) / (b.z - a.z));
                        } else if a.z > front {
                            lowest = lowest.min(a.y.min(b.y));
                        }
                    }
                }
            }
            (top - lowest) * 10.0
        };
        assert!(over(&person(Sex::Male, 30.0, 45.0, 50.0)) < 0.0, "у стройного живот свисать не должен");
        let (young, old) = (over(&person(Sex::Male, 35.0, 80.0, 96.0)), over(&person(Sex::Male, 72.0, 80.0, 96.0)));
        // Крепкий живот лежит на ремне, старый свисает поверх него.
        assert!(young > -1.0 && old > young + 3.0, "живот ниже верхнего края ремня: в 35 лет на {young:.1} см, в 72 на {old:.1} см");
    }

    #[test]
    fn cloth_without_a_belt_hangs_without_folds() {
        let model = Model::load();
        let mut seen = 0;
        for age in [27.0, 45.0, 60.0, 80.0] {
            for (weight, belly, sides) in [(99.0, 50.0, 50.0), (97.0, 70.0, 85.0), (95.0, 96.0, 45.0), (100.0, 100.0, 90.0)] {
                let mut p = person(Sex::Male, age, weight, belly);
                p.set(Slider::Sides, sides);
                let shape = Shape::new(&model, &p);
                if shape.strap.is_some() {
                    continue;
                }
                seen += 1;
                for (part, t) in ["shirt", "skirt"].into_iter().flat_map(|part| model.part(part).step_by(3).map(move |t| (part, t))) {
                    let [a, b, c] = [0, 1, 2].map(|k| model.triangles[(t + k) as usize] as usize);
                    let middle = (model.rest[a] + model.rest[b] + model.rest[c]) / 3.0;
                    let arms = [a, b, c].iter().any(|i| model.fat_places[*i][4] > 60);
                    // Низ верхней части спрятан под подолом, складок на нём никто не увидит.
                    let shown = if part == "shirt" { BELT..2.8 } else { HEM..2.8 };
                    if arms || !shown.contains(&middle.y) {
                        continue;
                    }
                    let out = Vec3::new(middle.x, 0.0, middle.z - AXIS).normalize();
                    let faces = |points: &[Vec3]| (points[b] - points[a]).cross(points[c] - points[a]).dot(out);
                    // Узкие полоски у краёв ремня, где три точки почти на одной линии, не в счёт.
                    assert!(faces(&shape.points) > -0.004 || faces(&model.rest) < 0.006, "ткань завернулась: {age} лет, вес {weight}, живот {belly}, место {middle:.2}");
                }
            }
        }
        assert!(seen > 8, "людей без ремня всего {seen}");
    }

    /// Складка под животом косая, а ряды сетки ровные. Кожа вдоль неё должна гнуться мягко, а не зубцами.
    #[test]
    fn skin_under_the_belly_has_no_teeth() {
        let model = Model::load();
        let skin = &model.triangles[model.part("skin").start as usize..model.part("skin").end as usize];
        for (sex, age, weight, belly) in [(Sex::Male, 35.0, 80.0, 96.0), (Sex::Male, 45.0, 75.0, 50.0), (Sex::Male, 40.0, 88.0, 90.0), (Sex::Male, 72.0, 84.0, 90.0), (Sex::Female, 35.0, 80.0, 96.0), (Sex::Female, 70.0, 88.0, 85.0)] {
            let shape = Shape::new(&model, &person(sex, age, weight, belly));
            let mut sides: HashMap<(u16, u16), Vec3> = HashMap::new();
            let mut sharp = 0;
            for t in skin.chunks_exact(3) {
                let middle = t.iter().map(|i| model.rest[*i as usize]).sum::<Vec3>() / 3.0;
                let bin = middle.x.abs().atan2(middle.z - AXIS).to_degrees() / 10.0;
                if !(0.3..1.9).contains(&middle.y) || bin > 11.0 || middle.x.abs() > 2.0 {
                    continue;
                }
                let [a, b, c] = [0, 1, 2].map(|k| shape.points[t[k] as usize]);
                let normal = (b - a).cross(c - a).normalize_or_zero();
                for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                    if let Some(other) = sides.insert((a.min(b), a.max(b)), normal) {
                        sharp += (other.dot(normal) < 0.34) as usize;
                    }
                }
            }
            // Без сглаживания таких изломов было от 50 до 90 у полных.
            assert!(sharp < 25, "{sex:?} {age} лет, вес {weight}: резких изломов кожи под животом {sharp}");
        }
    }

    /// Низ большого живота, каким он виден спереди: круглая дуга от бедра до бедра. Не угол, не волна
    /// и не фигурная скобка. Пупок сидит около самого выпуклого места, а не висит над ним.
    #[test]
    fn a_big_belly_ends_in_a_round_arc_and_carries_the_navel() {
        let model = Model::load();
        for (sex, age, weight, belly) in [(Sex::Male, 45.0, 82.0, 90.0), (Sex::Male, 72.0, 80.0, 85.0), (Sex::Male, 50.0, 100.0, 100.0), (Sex::Male, 45.0, 93.0, 65.0), (Sex::Male, 27.0, 97.0, 50.0), (Sex::Female, 70.0, 88.0, 85.0), (Sex::Female, 50.0, 100.0, 50.0)] {
            let p = person(sex, age, weight, belly);
            let shape = Shape::new(&model, &p);
            let bones = pose::bones(&model, &shape, pose::Motion { stoop: pose::stoop(&p), ..Default::default() });
            let skin: Vec<(Vec3, Vec3)> = model.torso.spots.iter().filter(|s| s.layer == Layer::Skin && s.bin < 9.0 && s.share > 0.9 && shape.bare[s.index] > 0.9)
                .map(|s| (model.rest[s.index], shape.stand(&model, &bones, s.index))).collect();
            let half = skin.iter().map(|(_, q)| q.x.abs()).fold(0.0, f32::max);
            // Самая низкая кожа живота в шести полосах от середины к боку.
            let low: Vec<f32> = (0..6).map(|k| {
                let (from, to) = (half * 0.14 * k as f32, half * 0.14 * (k + 1) as f32);
                skin.iter().filter(|(_, q)| (from..to).contains(&q.x.abs())).map(|(_, q)| q.y).fold(f32::MAX, f32::min)
            }).collect();
            let rise: Vec<f32> = low.windows(2).map(|w| w[1] - w[0]).collect();
            assert!(rise.iter().all(|r| *r > -0.06), "{sex:?} {age} лет: низ живота волной {low:.2?}");
            assert!(rise[0] < 0.15 && rise[4] > rise[0], "{sex:?} {age} лет: низ живота углом {low:.2?}");
            let navel = skin.iter().min_by(|a, b| a.0.distance(Vec3::new(0.0, NAVEL, 1.27)).total_cmp(&b.0.distance(Vec3::new(0.0, NAVEL, 1.27)))).expect("пупок на животе").1;
            let far = skin.iter().filter(|(_, q)| q.x.abs() < 0.3).map(|(_, q)| q.z).fold(f32::MIN, f32::max);
            assert!(far - navel.z < 0.35, "{sex:?} {age} лет: пупок на {:.1} см позади самого выпуклого места", (far - navel.z) * 10.0);
        }
    }

    #[test]
    fn no_belt_is_long_enough_for_the_hugest() {
        let model = Model::load();
        let shape = Shape::new(&model, &person(Sex::Male, 60.0, 100.0, 90.0));
        assert!(shape.girth_cm > LONGEST && shape.strap.is_none());
    }
}
