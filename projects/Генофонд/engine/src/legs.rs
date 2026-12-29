//! Штанина падает с бедра почти прямо, поэтому у колена и на икре ткань отстаёт от ноги. Выкройка этого припуска
//! снята с обычной фигуры. У худого бедро тоньше, и с тем же припуском штаны вышли бы узкими в бедре и широкими
//! в икре. Поэтому припуск ужимаем под каждого человека: ткань падает с его собственного бедра.

use glam::{Vec2, Vec3};
use std::f32::consts::TAU;

/// Высоты, на которых меряем ногу: от середины бедра до сапога, через каждые 2 см. И направления вокруг неё.
const TOP: f32 = -0.9;
const STEP: f32 = 0.2;
const LEVELS: usize = 22;
const TURNS: usize = 24;
/// Насколько стойка сводит ноги против выкройки, как `STANCE` в `инструменты/модель/trunk.py`.
const STANCE: f32 = 0.089;

struct Spot {
    index: usize,
    leg: usize,
    level: f32,
}

pub struct Legs {
    spots: Vec<Spot>,
    /// Точки коротких штанов: какая нога, сколько от края вверх (1 у края, 0 у паха).
    shorts: Vec<(usize, usize, f32)>,
    /// Точки кожи на каждой высоте: сначала левая нога, потом правая.
    rings: Vec<Vec<usize>>,
    /// Припуск на обычной фигуре.
    usual: Vec<f32>,
}

impl Legs {
    pub fn new(rest: &[Vec3], skin: &[usize], trousers: &[usize], shorts: &[usize]) -> Legs {
        let leg = |p: Vec3| (p.x < 0.0) as usize;
        let rings = (0..2 * LEVELS).map(|k| {
            let y = TOP - STEP * (k % LEVELS) as f32;
            skin.iter().copied().filter(|&i| leg(rest[i]) == k / LEVELS && (rest[i].y - y).abs() < 0.6 * STEP).collect()
        }).collect();
        let spots = trousers.iter().map(|&i| (i, (TOP - rest[i].y) / STEP)).filter(|(_, level)| (0.0..LEVELS as f32 - 1.0).contains(level))
            .map(|(index, level)| Spot { index, leg: leg(rest[index]), level }).collect();
        let shorts = shorts.iter().map(|&i| (i, leg(rest[i]), ((-0.6 - rest[i].y) / 1.2).clamp(0.0, 1.0))).filter(|s| s.2 > 0.0).collect();
        let mut legs = Legs { spots, rings, shorts, usual: vec![] };
        legs.usual = legs.loose(rest, 1.0);
        legs
    }

    /// Насколько ткань отстояла бы от ноги, если бы падала с бедра этого человека.
    fn loose(&self, points: &[Vec3], scale: f32) -> Vec<f32> {
        let flat = |i: usize| Vec2::new(points[i].x, points[i].z);
        let mut middle = vec![Vec2::ZERO; 2 * LEVELS];
        let mut reach = vec![[0.0f32; TURNS]; 2 * LEVELS];
        for (k, ring) in self.rings.iter().enumerate() {
            let (low, high) = ring.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), &i| (a.min(flat(i)), b.max(flat(i))));
            middle[k] = 0.5 * (low + high);
            for (t, far) in reach[k].iter_mut().enumerate() {
                let way = Vec2::from_angle(t as f32 / TURNS as f32 * TAU);
                *far = ring.iter().map(|&i| (flat(i) - middle[k]).dot(way)).fold(0.0, f32::max) + 0.09 * scale;
            }
            if k % LEVELS > 0 {
                // Ткань не уже, чем выше, и только чуть сужается к щиколотке.
                let above = reach[k - 1];
                (0..TURNS).for_each(|t| reach[k][t] = (reach[k][t] - 0.02 * scale).max(above[t] - 0.058 * STEP * scale));
            }
        }
        self.spots.iter().map(|s| {
            let (row, part) = (s.leg * LEVELS + s.level as usize, s.level.fract());
            let away = flat(s.index) - middle[row].lerp(middle[row + 1], part);
            let turn = away.to_angle().rem_euclid(TAU) / TAU * TURNS as f32;
            let ring = |k: usize| { let t = turn as usize % TURNS; reach[k][t] + (reach[k][(t + 1) % TURNS] - reach[k][t]) * turn.fract() };
            ((ring(row) + (ring(row + 1) - ring(row)) * part - away.length()) / scale).clamp(0.05, 0.42)
        }).collect()
    }

    /// Край коротких штанов ровный, когда человек стоит. Выкройка снята с ноги, отставленной в сторону, а у мужчин и женщин
    /// внутренняя сторона бедра ещё и разной высоты, поэтому край шёл наискосок.
    pub fn level(&self, points: &mut [Vec3], narrow: f32) {
        let stance = STANCE + crate::pose::CLOSER * narrow;
        for leg in 0..2 {
            let hem: Vec<Vec3> = self.shorts.iter().filter(|s| s.1 == leg && s.2 > 0.98).map(|s| points[s.0]).collect();
            let middle = hem.iter().sum::<Vec3>() / hem.len().max(1) as f32;
            let slope = |way: fn(Vec3) -> f32| {
                let (up, all) = hem.iter().map(|p| *p - middle).fold((0.0, 1e-6), |(up, all), d| (up + way(d) * d.y, all + way(d).powi(2)));
                up / all
            };
            let (aside, ahead) = (slope(|d| d.x) - if leg == 0 { stance } else { -stance }, slope(|d| d.z));
            for (i, _, share) in self.shorts.iter().filter(|s| s.1 == leg) {
                let d = points[*i] - middle;
                points[*i].y -= (d.x * aside + d.z * ahead) * share * share * (3.0 - 2.0 * share);
            }
        }
    }

    /// Какую долю обычного припуска оставить в каждой точке штанов. Шире выкройки они не становятся.
    pub fn ease(&self, points: &[Vec3], scale: f32) -> Vec<(usize, f32)> {
        self.loose(points, scale).iter().zip(&self.usual).zip(&self.spots).map(|((now, usual), s)| (s.index, (now / usual).min(1.0))).collect()
    }
}
