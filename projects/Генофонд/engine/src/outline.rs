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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Model;
    use crate::shape::Shape;
    use genofond_core::{Person, Sex, Slider, random::Random};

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
