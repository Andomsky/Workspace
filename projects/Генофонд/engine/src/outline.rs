//! Линия бока, если смотреть спереди: от бедра к талии и от талии к груди. Ползунки таза, талии, клетки и длины туловища
//! складываются, и на коротком туловище линия ломалась, а талия уезжала на рёбра. Здесь линия подводится к ближайшей из тех,
//! какие бывают у людей: она плавная, не круче `STEEP`, а самое узкое место лежит между гребнем таза и нижним ребром. Если
//! для этого талии надо стать шире, она становится шире (слова владельца, 29.12).

use crate::nearest::{Rule, nearest};
use glam::Vec3;

/// Высоты нейтрального тела, на которых меряем линию: от верха бедра почти до подмышки. Выше нельзя: внутренняя сторона руки
/// свисает ниже подмышки, и линия приняла бы её за бок.
const LOW: f32 = -0.40;
const STEP: f32 = 0.10;
const LEVELS: usize = 43;
/// Самая высокая точка кожи под подмышкой, которая ещё бок, а не рука.
const PIT: f32 = 3.93;
/// Сколько точек у линии на равном шаге по настоящей высоте: примерно через сантиметр.
const ROWS: usize = 46;
/// Гребень таза и нижнее ребро сбоку на нейтральном теле (`инструменты/модель/anatomy.py`). Талия бывает только между ними.
pub const WAIST: [f32; 2] = [2.0, 2.55];
/// Круче линия не идёт: тангенс 30 градусов.
const STEEP: f64 = 0.577;
/// Самый крутой изгиб внутрь, у талии, и наружу, у таза и рёбер. На единицу тела: радиус 12 и 13 см.
const HOLLOW: f64 = 0.85;
const ROUND: f64 = 0.75;

/// Полуширина тела на каждой настоящей высоте и насколько её надо изменить.
pub struct Line {
    low: f32,
    gap: f32,
    wide: Vec<f32>,
    shift: Vec<f32>,
}

/// Рёбра сетки сбоку туловища: все, и отдельно те, что пересекают каждую высоту нейтрального тела, с долей пути между концами.
pub struct Outline {
    edges: Vec<(u16, u16)>,
    crossing: Vec<Vec<(u16, u16, f32)>>,
}

fn ramp(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn level(k: usize) -> f32 {
    LOW + STEP * k as f32
}

impl Outline {
    /// `trunk`: лежит ли точка на туловище или бедре, а не на руке.
    pub fn new(rest: &[Vec3], skin: &[u16], trunk: impl Fn(usize) -> bool) -> Outline {
        let mut edges: Vec<(u16, u16)> = skin.chunks_exact(3).flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])]).map(|(a, b)| (a.min(b), a.max(b))).collect();
        edges.sort_unstable();
        edges.dedup();
        let side = |i: u16| { let p = rest[i as usize]; trunk(i as usize) && p.x.abs().atan2(p.z - 0.30).to_degrees() > 40.0 && p.x.abs().atan2(p.z - 0.30).to_degrees() < 140.0 };
        edges.retain(|(a, b)| side(*a) && side(*b));
        edges.retain(|(a, b)| rest[*a as usize].y.max(rest[*b as usize].y) < PIT);
        let crossing = (0..LEVELS).map(|k| edges.iter().filter_map(|&(a, b)| {
            let (from, to) = (rest[a as usize].y, rest[b as usize].y);
            let t = (level(k) - from) / (to - from);
            (0.0..=1.0).contains(&t).then_some((a, b, t))
        }).collect()).collect();
        Outline { edges, crossing }
    }

    /// Силуэт: полуширина на `ROWS` равных высотах от `low` через `gap`, каким его видно спереди.
    pub fn silhouette(&self, points: &[Vec3], low: f32, gap: f32) -> Vec<f32> {
        let mut far = [vec![0.0f32; ROWS], vec![0.0f32; ROWS]];
        for &(a, b) in &self.edges {
            let (a, b) = (points[a as usize], points[b as usize]);
            let (a, b) = if a.y < b.y { (a, b) } else { (b, a) };
            let side = &mut far[(a.x < 0.0) as usize];
            for i in (((a.y - low) / gap).ceil().max(0.0) as usize)..ROWS {
                let h = low + gap * i as f32;
                if h > b.y { break; }
                side[i] = side[i].max((a.x + (b.x - a.x) * (h - a.y) / (b.y - a.y).max(1e-5)).abs());
            }
        }
        // Самый верхний ряд может лечь чуть выше последнего ребра: там бок такой же, как под ним.
        for side in &mut far {
            (1..ROWS).for_each(|i| if side[i] == 0.0 { side[i] = side[i - 1] });
        }
        (0..ROWS).map(|i| 0.5 * (far[0][i] + far[1][i])).collect()
    }

    /// Полуширина и настоящая высота тела на каждом уровне. Правая и левая стороны усреднены.
    pub fn measure(&self, points: &[Vec3]) -> [(f32, f32); LEVELS] {
        std::array::from_fn(|k| {
            let far = |sign: f32| self.crossing[k].iter().map(|&(a, b, t)| points[a as usize].lerp(points[b as usize], t)).map(|p| (p.x * sign, p.y))
                .fold((f32::MIN, 0.0), |far, p| if p.0 > far.0 { p } else { far });
            let (a, b) = (far(1.0), far(-1.0));
            ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0)
        })
    }

    /// Самое узкое место, его высота на нейтральном теле.
    pub fn waist(line: &[(f32, f32); LEVELS], size: f32) -> f32 {
        let inside = || (0..LEVELS).filter(|k| (1.55..3.45).contains(&level(*k)));
        let least = inside().map(|k| line[k].0).fold(f32::MAX, f32::min);
        let (sum, all) = inside().fold((0.0, 0.0), |(sum, all), k| { let near = (-(line[k].0 - least) / (0.010 * size)).exp(); (sum + level(k) * near, all + near) });
        sum / all
    }

    /// Ближайшая человеческая линия к той, что вышла из ползунков.
    /// `stout`: 1 у полных. Живот и бока у них шире клетки, и талии нет. У всех остальных клетка и таз шире талии всегда.
    pub fn fair(&self, points: &[Vec3], size: f32, stout: f32) -> Line {
        let own = self.measure(points);
        let narrow = Self::waist(&own, size);
        let free = stout as f64;
        // Дальше всё по настоящей высоте с ровным шагом: у короткого туловища те же места лежат теснее.
        let (low, high) = (own[0].1, own[LEVELS - 1].1);
        let gap = (high - low) / (ROWS - 1) as f32;
        let along = |of: &dyn Fn(usize) -> f32, x: f32, by: &dyn Fn(usize) -> f32| {
            let k = (1..LEVELS - 1).find(|k| by(*k) >= x).unwrap_or(LEVELS - 1);
            of(k - 1) + (of(k) - of(k - 1)) * ((x - by(k - 1)) / (by(k) - by(k - 1)).max(1e-4)).clamp(0.0, 1.0)
        };
        let height = |k: usize| own[k].1;
        let rows: Vec<f32> = (0..ROWS).map(|i| low + gap * i as f32).collect();
        let seen = self.silhouette(points, low, gap);
        let before: Vec<f64> = seen.iter().map(|x| *x as f64).collect();
        // Таз и грудь стоят на своих костях, подаётся мягкое между ними.
        let firm: Vec<f64> = rows.iter().map(|h| { let y = along(&level, *h, &height); 1.0 + 60.0 * (1.0 - ramp(0.1, 1.6, y) * (1.0 - ramp(3.1, 3.9, y))) as f64 }).collect();
        let place = along(&height, narrow.clamp(WAIST[0], WAIST[1]), &level);
        let (gap, size) = (gap as f64, size as f64);
        let mut rules = vec![];
        for k in 0..ROWS - 1 {
            // Ниже талии линия только сходится, выше только расходится, и чем дальше от неё, тем заметнее.
            let away = (rows[k] as f64 + gap / 2.0 - place as f64) / size;
            let opens = 0.13 * ((away - 0.05) / 0.4).clamp(0.0, 1.0) * (1.0 - free);
            let closes = 0.13 * ((-away - 0.05) / 0.4).clamp(0.0, 1.0) * (1.0 - free);
            let most = if away > 0.0 { STEEP } else { (0.05 + 1.1 * (away + 0.05).max(0.0)).min(STEEP) - closes } + free;
            let least = if away < 0.0 { -STEEP } else { (-0.05 + 1.1 * (away - 0.05).min(0.0)).max(-STEEP) + opens } - free;
            rules.push(Rule::slope(k, gap, least.min(most - 0.02), most));
        }
        let more = (1.0 + 2.0 * free) / size;
        rules.extend((0..ROWS - 2).map(|k| Rule::bend(k, gap, -ROUND * more, HOLLOW * more)));
        let after = nearest(&before, &firm, &rules);
        Line { low, gap: gap as f32, shift: after.iter().zip(&before).map(|(a, b)| (a - b) as f32).collect(), wide: seen }
    }
}

impl Line {
    /// На сколько сдвинуть вбок точку `p`, которая на нейтральном теле стоит на высоте `y`.
    pub fn shift(&self, p: Vec3, y: f32) -> f32 {
        let row = ((p.y - self.low) / self.gap).clamp(0.0, ROWS as f32 - 1.001);
        let k = row as usize;
        let at = |of: &[f32]| of[k] + (of[k + 1] - of[k]) * row.fract();
        p.x.signum() * at(&self.shift) * ramp(0.15, 0.92, p.x.abs() / at(&self.wide).max(0.1)) * ramp(-0.3, 0.2, y) * (1.0 - ramp(3.4, 3.8, y))
    }
}

/// Линии туловища сверху вниз в каждом направлении. Где быть талии, решает `Outline`, а эти следят, чтобы нигде не было
/// ступеньки. Глубокая клетка над короткой поясницей обрывалась на трёх сантиметрах, втянутый живот и полные бока сходились бороздой, и поперёк тела ложилась
/// ступенька (владелец, 29.12). Здесь линия в каждом направлении гнётся не резче, чем у людей.
pub struct Meridians(Vec<Meridian>);

struct Meridian {
    /// Направление: сколько градусов от середины живота.
    turn: f32,
    /// Самый крутой скат от рёбер к пояснице и от таза.
    steep: [f64; 2],
    /// На какой доле высоты кончается таз.
    haunch: f32,
    /// Где направление пересекает рёбра сетки, снизу вверх, слева и справа: концы ребра и доля пути между ними.
    cuts: [Vec<(u16, u16, f32)>; 2],
    /// На какую долю линия короче, когда над ней грудь.
    bust: f32,
}

/// Направление, самый крутой скат от рёбер к пояснице, самый крутой скат от таза, низ и верх линии на нейтральном теле и её верх под
/// грудью взрослых женщин. Низ это лобок и верх ягодиц, верх это грудные мышцы, подмышка и середина лопаток. Ямку пупка и желобок
/// позвоночника линии не видят: до 15° и дальше 165° кожа едет вместе с соседней линией.
const TURNS: [(f32, f64, f64, [f32; 3]); 11] = [
    (15.0, 0.42, STEEP, [0.90, 3.80, 3.25]), (30.0, 0.36, STEEP, [0.90, 3.80, 3.25]), (45.0, 0.30, STEEP, [1.00, 3.70, 3.20]), (60.0, 0.32, STEEP, [1.00, 3.70, 3.20]),
    (75.0, 0.42, STEEP, [1.10, 3.70, 3.30]), (90.0, STEEP, STEEP, [1.10, 3.70, 3.70]), (105.0, 0.45, STEEP, [1.20, 3.70, 3.70]),
    (120.0, 0.40, 0.70, [1.30, 3.80, 3.80]), (135.0, 0.38, 0.90, [1.35, 4.00, 4.00]), (150.0, 0.40, 1.00, [1.35, 4.30, 4.30]), (165.0, 0.42, 1.00, [1.35, 4.30, 4.30]),
];
/// Ниже этой высоты начинаются таз и низ живота: там линия может и расходиться кверху, круче чем у рёбер.
const HAUNCH: f32 = 2.0;
const PAUNCH: f64 = 0.60;
/// Самый резкий изгиб: радиус 12 см. Наклон от таза везде не круче `STEEP`.
const CURL: f64 = 0.82;
/// Ось туловища, как у `waist`.
const AXIS: f32 = 0.30;

impl Meridians {
    pub fn new(rest: &[Vec3], skin: &[u16], trunk: impl Fn(usize) -> bool) -> Meridians {
        let mut edges: Vec<(u16, u16)> = skin.chunks_exact(3).flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])]).map(|(a, b)| (a.min(b), a.max(b))).collect();
        edges.sort_unstable();
        edges.dedup();
        edges.retain(|(a, b)| trunk(*a as usize) && trunk(*b as usize));
        let turn = |i: u16| rest[i as usize].x.abs().atan2(rest[i as usize].z - AXIS).to_degrees();
        Meridians(TURNS.iter().map(|&(at, ribs, hips, [low, high, under])| {
            let cuts = [1.0f32, -1.0].map(|sign| {
                let mut cuts: Vec<(f32, u16, u16, f32)> = edges.iter().filter(|(a, b)| [a, b].iter().all(|i| rest[**i as usize].x * sign > -1e-4)).filter_map(|&(a, b)| {
                    let t = (at - turn(a)) / (turn(b) - turn(a));
                    let y = rest[a as usize].y + (rest[b as usize].y - rest[a as usize].y) * t;
                    ((0.0..=1.0).contains(&t) && (low..high).contains(&y)).then_some((y, a, b, t))
                }).collect();
                cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
                cuts.into_iter().map(|(_, a, b, t)| (a, b, t)).collect()
            });
            Meridian { turn: at, steep: [ribs, hips], haunch: (HAUNCH - low) / (high - low), cuts, bust: (high - under) / (high - low) }
        }).collect())
    }

    /// Ближайшие человеческие линии. `bust`: насколько выражена грудь, под ней линии кончаются ниже.
    pub fn fair(&self, points: &[Vec3], size: f32, bust: f32) -> Vec<(f32, Bent)> {
        self.0.iter().map(|m| {
            let (sin, cos) = m.turn.to_radians().sin_cos();
            // Линия на теле: высота и сколько от оси. Ряды кожи могут чуть зайти друг за друга, высоту держим по порядку.
            let lines = [0, 1].map(|side| {
                let mut line: Vec<(f32, f32)> = m.cuts[side].iter().map(|&(a, b, t)| points[a as usize].lerp(points[b as usize], t)).map(|p| (p.y, p.x.abs() * sin + (p.z - AXIS) * cos)).collect();
                (1..line.len()).for_each(|i| line[i].0 = line[i].0.max(line[i - 1].0 + 1e-4));
                line
            });
            let end = |last: bool| lines.iter().map(|l| if last { l[l.len() - 1].0 } else { l[0].0 }).sum::<f32>() / 2.0;
            let low = end(false);
            let gap = (end(true) - low) * (1.0 - m.bust * bust) / (ROWS - 1) as f32;
            let mut far = vec![0.0f32; ROWS];
            for line in &lines {
                let mut k = 1;
                for (i, far) in far.iter_mut().enumerate() {
                    let h = low + gap * i as f32;
                    while k < line.len() - 1 && line[k].0 < h { k += 1; }
                    let (a, b) = (line[k - 1], line[k]);
                    *far += 0.5 * (a.1 + (b.1 - a.1) * ((h - a.0) / (b.0 - a.0)).clamp(0.0, 1.0));
                }
            }
            (m.turn, Bent::new(low, gap, far, size, m.steep, m.haunch / (1.0 - m.bust * bust)))
        }).collect()
    }

    /// Насколько сдвинуть наружу точку на высоте `y`, которая на нейтральном теле смотрит в сторону `turn`.
    pub fn shift(lines: &[(f32, Bent)], y: f32, turn: f32) -> f32 {
        // Между соседними направлениями сдвиг переходит плавно.
        let turn = turn.clamp(TURNS[0].0, TURNS[TURNS.len() - 1].0);
        lines.iter().map(|(at, bent)| (ramp(15.0, 0.0, (turn - at).abs()), bent)).filter(|n| n.0 > 0.0).map(|(w, bent)| w * bent.along(y)).sum()
    }
}

/// Насколько подать наружу каждую высоту.
pub struct Bent {
    low: f32,
    gap: f32,
    #[cfg(test)]
    far: Vec<f32>,
    shift: Vec<f32>,
}

impl Bent {
    /// Ближайшая человеческая линия к `far`: изгиб не резче `CURL`, наклон от рёбер и от таза не круче `steep`. `haunch`: где кончается таз.
    fn new(low: f32, gap: f32, far: Vec<f32>, size: f32, [ribs, hips]: [f64; 2], haunch: f32) -> Bent {
        let before: Vec<f64> = far.iter().map(|z| *z as f64).collect();
        // Таз и клетка стоят на костях, подаётся мягкое между ними.
        let firm: Vec<f64> = (0..ROWS).map(|i| { let t = i as f32 / (ROWS - 1) as f32; 1.0 + 40.0 * (1.0 - ramp(0.0, 0.30, t) * (1.0 - ramp(0.80, 1.0, t))) as f64 }).collect();
        let (step, size) = (gap as f64, size as f64);
        let mut rules: Vec<Rule> = (0..ROWS - 1).map(|i| {
            let up = ramp(haunch - 0.06, haunch + 0.06, (i as f32 + 0.5) / (ROWS - 1) as f32) as f64;
            Rule::slope(i, step, -hips + (hips - STEEP) * up, PAUNCH + (ribs - PAUNCH) * up)
        }).collect();
        rules.extend((0..ROWS - 2).map(|i| Rule::bend(i, step, -CURL / size, CURL / size)));
        // Изгиб от одной высоты к другой не больше этого, а вместе с наклоном правила всегда выполнимы.
        let calm = rules.iter().all(|r| { let v: f64 = r.terms.iter().enumerate().filter(|t| *t.1 != 0.0).map(|(i, a)| a * before[r.first + i]).sum(); v >= r.least && v <= r.most });
        let after = if calm { before.clone() } else { nearest(&before, &firm, &rules) };
        Bent { low, gap, #[cfg(test)] far, shift: after.iter().zip(&before).map(|(a, b)| (a - b) as f32).collect() }
    }

    /// Сдвиг линии на высоте `y`. У самых краёв она стоит на месте, за ними тем более.
    fn along(&self, y: f32) -> f32 {
        let row = (y - self.low) / self.gap;
        let fade = ramp(0.0, 4.0, row) * (1.0 - ramp(ROWS as f32 - 5.0, ROWS as f32 - 1.0, row));
        if fade <= 0.0 { return 0.0; }
        let row = row.clamp(0.0, ROWS as f32 - 1.001);
        (self.shift[row as usize] + (self.shift[row as usize + 1] - self.shift[row as usize]) * row.fract()) * fade
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Model;
    use crate::shape::Shape;
    use genofond_core::{Person, Sex, Slider, random::Random};

    /// Как бы ни стояли ползунки, у стройных туловище без ступенек в любом направлении. Владелец увидел дугу поперёк живота, 29.12.
    #[test]
    fn the_trunk_has_no_step_in_any_direction_whatever_the_sliders() {
        let model = std::env::var("GENOFOND_MODEL").map_or_else(|_| Model::load(), |f| Model::read(&std::fs::read(f).unwrap()));
        let mut random = Random::new(31);
        let mut worst = [(0.0f32, String::new()), (0.0, String::new())];
        for i in 0..80 {
            let sex = if i % 2 == 0 { Sex::Male } else { Sex::Female };
            let mut p = Person { sex, age: 28.0, weight: random.range(28.0, 52.0), muscle: random.range(30.0, 60.0), ..Default::default() };
            let mut set = String::new();
            for s in [Slider::ChestDepth, Slider::TorsoLength, Slider::Waist, Slider::WaistHeight, Slider::BackCurve, Slider::Sternum, Slider::TorsoVshape, Slider::LegLength, Slider::Belly, Slider::Sides, Slider::TrainBack, Slider::TrainCore] {
                let v = if random.range(0.0, 1.0) < 0.5 { 0.0 } else { 100.0 };
                p.set(s, v);
                set += &format!("{}={v} ", s.info().id);
            }
            let shape = Shape::new(&model, &p);
            let size = shape.points.iter().map(|q| q.y).fold(0.0, f32::max) / 17.2;
            for (turn, line) in model.torso.meridians.fair(&shape.points, size, (sex == Sex::Female) as u8 as f32) {
                // Круглый живот лепит `arrange`: под ним складка, и это правильно.
                if turn < 100.0 && p.get(Slider::Belly) > 50.0 { continue; }
                // Излом за три сантиметра посередине линии, где нет ни грудных мышц, ни лобка. У обычных людей до 20, у №3 на снимке владельца было 39. Край
                // пояса белья ниже: под ним кожа чуть вдавлена.
                let rows = (0.3 * size / line.gap).round().max(1.0) as usize;
                let lean = |r: usize| ((line.far[r + 1] - line.far[r]) / line.gap).atan().to_degrees();
                for r in ROWS / 4..ROWS * 4 / 5 - rows {
                    let bend = (lean(r + rows) - lean(r)).abs();
                    let k = (turn > 90.0) as usize;
                    if bend > worst[k].0 { worst[k] = (bend, format!("{sex:?} {i} в направлении {turn}° на {:.0}%: {set}", 100.0 * r as f32 / ROWS as f32)); }
                }
            }
        }
        for (bend, who) in &worst { println!("{bend:.0}° {who}"); }
        for (bend, who) in worst { assert!(bend < 28.0, "тело ломается на {bend:.0}°: {who}"); }
    }

    /// Излом меряем за три сантиметра: до правки, на снимках владельца, он доходил до 38 градусов.
    /// Какие бы ползунки ни выкрутили, линия бока плавная, клетка и таз шире талии, а талия стоит между гребнем таза и нижним ребром.
    #[test]
    fn the_side_line_stays_human_whatever_the_sliders() {
        let model = std::env::var("GENOFOND_MODEL").map_or_else(|_| Model::load(), |f| Model::read(&std::fs::read(f).unwrap()));
        let mut random = Random::new(29);
        for i in 0..160 {
            let sex = if i % 2 == 0 { Sex::Male } else { Sex::Female };
            let mut p = Person { sex, age: 28.0, weight: random.range(24.0, 58.0), muscle: random.range(30.0, 70.0), ..Default::default() };
            for s in [Slider::Waist, Slider::WaistHeight, Slider::Hips, Slider::ChestWidth, Slider::TorsoVshape, Slider::TorsoLength, Slider::Shoulders, Slider::LegLength, Slider::SexLook] {
                p.set(s, if random.range(0.0, 1.0) < 0.5 { 0.0 } else { 100.0 });
            }
            let set = Slider::ALL.iter().filter(|s| (p.get(**s) - s.info().default).abs() > 1.0).map(|s| format!("{}={:.0}", s.info().id, p.get(*s))).collect::<Vec<_>>().join(" ");
            let shape = Shape::new(&model, &p);
            let cm = shape.height_cm / shape.points.iter().map(|p| p.y).fold(0.0, f32::max);
            let line = model.torso.outline.measure(&shape.points).map(|(x, y)| (x * cm, y * cm));
            let (low, high) = (line[7].1, line[41].1);
            let gap = (high - low) / (ROWS - 1) as f32;
            let seen: Vec<f32> = model.torso.outline.silhouette(&shape.points, low / cm, gap / cm).iter().map(|x| x * cm).collect();
            // Рука не попала в линию: у самой подмышки бок не прыгает.
            let jump = seen.windows(2).map(|w| (w[1] - w[0]).abs() / gap).fold(0.0, f32::max);
            assert!(jump < 1.0, "{sex:?} {i}: скачок бока в {jump:.1} раза круче 45°, {set}");
            let at = |h: f32| { let r = ((h - low) / gap).clamp(0.0, ROWS as f32 - 1.001); seen[r as usize] + (seen[r as usize + 1] - seen[r as usize]) * r.fract() };
            let lean = |h: f32| ((at(h + 1.5) - at(h - 1.5)) / 3.0).atan().to_degrees();
            for k in 0..((high - low - 6.0) as usize) {
                let h = low + 3.0 + k as f32;
                assert!((lean(h + 1.5) - lean(h - 1.5)).abs() < 24.0, "{sex:?} {i}: излом бока {:.0}° на {h:.0} см, {set}", lean(h + 1.5) - lean(h - 1.5));
                assert!(lean(h).abs() < 40.0, "{sex:?} {i}: бок идёт под {:.0}°, {set}", lean(h));
            }
            let narrow = Outline::waist(&line.map(|(x, y)| (x / 10.0, y / 10.0)), 1.0);
            let widest = |from: usize, to: usize| line[from..to].iter().map(|p| p.0).fold(0.0, f32::max);
            let waist = line[20..36].iter().map(|p| p.0).fold(f32::MAX, f32::min);
            // Когда широки и таз, и талия, и клетка, туловище прямое, и узкое место на нём еле заметно: даём пару сантиметров запаса.
            assert!((WAIST[0] - 0.22..WAIST[1] + 0.32).contains(&narrow), "{sex:?} {i}: талия на высоте {narrow:.2}, {set}");
            assert!(widest(38, LEVELS) > 1.02 * waist && widest(4, 18) > 1.02 * waist, "{sex:?} {i}: клетка {:.1}, талия {waist:.1}, таз {:.1}, {set}", widest(38, LEVELS), widest(4, 18));
        }
    }
}
