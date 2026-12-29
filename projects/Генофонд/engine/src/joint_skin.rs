//! Кожа у плечевого сустава. Тело сделано с разведёнными руками, а живёт с опущенными. Когда кости просто поворачивают кожу, она у
//! подмышки сминается и тонет в торсе («вдавливаются в торс или сминаются сильно», владелец, 29.12). Поэтому расправляем её уже в той
//! позе, в которой рука висит: крупную форму ведём плавно, а мелкий рельеф поверх неё остаётся своим. Одежде это нужно так же.

use crate::model::Model;
use crate::pose;
use glam::{Mat4, Vec3};

/// Сколько раз усредняем соседей: столько ребёр сетки занимает переход от туловища к руке.
const STEPS: usize = 14;

struct Spot {
    index: u32,
    /// Насколько здесь правим: 1 у сустава, 0 на краю.
    share: f32,
    /// Какую долю мелкого рельефа убрать: у самых краёв подмышки это не рельеф, а складки.
    calm: f32,
    near: Vec<u32>,
}

/// Одна часть модели: кожа или ткань. Соседи записаны местами в этом же списке.
struct Sheet(Vec<Spot>);

pub struct JointSkin(Vec<Sheet>);

fn ramp(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Где стоит сустав в позе с разведёнными руками. Рука уходит от него вниз и в сторону.
fn share(p: Vec3) -> f32 {
    let (x, y) = (p.x.abs(), p.y);
    // Вдоль руки: от сустава (1,95; 5,0) к локтю. Поперёк: от верха плеча до боковой стенки груди.
    let along = (x - 1.95) * 0.64 - (y - 5.0) * 0.77;
    let trunk = ramp(0.85, 1.45, x);
    trunk * (1.0 - ramp(1.1, 1.9, along)) * ramp(3.45, 3.95, y) * (1.0 - ramp(5.75, 6.0, y))
}

/// Задний и передний край подмышки, там кожа складывается у всех. Насколько складку разгладить.
fn calm(p: Vec3) -> f32 {
    let near = |at: [f32; 3], wide: f32| (-(Vec3::new(p.x.abs(), p.y, p.z).distance(at.into()) / wide).powi(4)).exp();
    (0.75 * near([1.86, 4.52, -0.32], 0.50)).max(0.60 * near([1.74, 4.38, 0.62], 0.36))
}

impl JointSkin {
    pub fn new(rest: &[Vec3], parts: &[&[u16]]) -> JointSkin {
        JointSkin(parts.iter().map(|triangles| {
            let mut near: std::collections::BTreeMap<u16, Vec<u16>> = Default::default();
            let mut edges: std::collections::HashMap<(u16, u16), usize> = Default::default();
            for t in triangles.chunks_exact(3) {
                for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                    *edges.entry((a.min(b), a.max(b))).or_default() += 1;
                    near.entry(a).or_default().push(b);
                    near.entry(b).or_default().push(a);
                }
            }
            // Край ткани тянется только вдоль себя.
            let mut rim: std::collections::HashMap<u16, Vec<u16>> = Default::default();
            for ((a, b), _) in edges.into_iter().filter(|e| e.1 == 1) {
                rim.entry(a).or_default().push(b);
                rim.entry(b).or_default().push(a);
            }
            let wide = |p: Vec3| p.x.abs() > 0.55 && p.x.abs() < 3.6 && p.y > 2.9 && p.y < 6.2;
            let ids: Vec<u16> = near.keys().copied().filter(|i| wide(rest[*i as usize])).collect();
            Sheet(ids.iter().map(|i| {
                let mut own = rim.get(i).unwrap_or(&near[i]).clone();
                own.sort_unstable();
                own.dedup();
                Spot { index: *i as u32, share: share(rest[*i as usize]), calm: calm(rest[*i as usize]), near: own.iter().filter_map(|n| ids.binary_search(n).ok()).map(|n| n as u32).collect() }
            }).collect())
        }).collect())
    }

    /// Расправляет кожу у плеч в позе `bones` и возвращает точки в позу, в которой их хранит модель.
    pub fn mend(&self, model: &Model, bones: &[Mat4], points: &mut [Vec3]) {
        for Sheet(spots) in &self.0 {
            let turn: Vec<Mat4> = spots.iter().map(|s| pose::hold(model, bones, s.index as usize, 0.0)).collect();
            let own: Vec<Vec3> = spots.iter().map(|s| points[s.index as usize]).collect();
            let posed: Vec<Vec3> = own.iter().zip(&turn).map(|(p, m)| m.transform_point3(*p)).collect();
            let smooth = |mut line: Vec<Vec3>| {
                for _ in 0..STEPS {
                    line = spots.iter().enumerate().map(|(k, s)| {
                        if s.near.is_empty() { return line[k]; }
                        line[k].lerp(s.near.iter().map(|n| line[*n as usize]).sum::<Vec3>() / s.near.len() as f32, 0.6)
                    }).collect();
                }
                line
            };
            let (flat, hung) = (smooth(own.clone()), smooth(posed.clone()));
            for (k, s) in spots.iter().enumerate().filter(|(_, s)| s.share > 0.0) {
                // Мелкий рельеф поворачивается вместе с костями, крупная форма берётся из самой позы.
                let detail = turn[k].transform_vector3(own[k] - flat[k]);
                let goal = posed[k].lerp(hung[k] + detail * (1.0 - s.calm), s.share);
                points[s.index as usize] = turn[k].inverse().transform_point3(goal);
            }
        }
    }
}
