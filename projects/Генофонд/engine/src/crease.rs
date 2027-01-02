//! Кожа лица не ломается резче, чем у обычных людей. Размеры лица держит `ruler`, сумму ползунков `relief`, но после них кожу
//! двигают ещё контур и губы, и несколько крайностей вместе давали то складку у рта, то уголок под носом.
//!
//! На каждом ребре сетки знаем, как резко кожа гнётся у обычных людей. Где у этого человека заметно резче, она чуть
//! расправляется, и только там. Обычных лиц это не касается вовсе.

use crate::model::Model;
use crate::shape;
use genofond_core::{Person, Sex};
use glam::Vec3;

/// На сколько градусов кожа может гнуться резче, чем у обычных людей.
const MORE: f32 = 30.0;
const ROUNDS: usize = 24;
/// Сколько раз разгонять ряды сетки у мешка под подбородком.
const BAG: usize = 20;
/// Мешок под подбородком круглый: сетка тут через сантиметр, и при радиусе два с лишним сантиметра столько градусов на ребро.
const ROUND: f32 = 30.0;

struct Edge {
    /// Концы ребра и вершины треугольников с двух сторон.
    points: [u16; 4],
    /// Место концов в `Crease::spots`. Губы и веки стоят на месте, их нет.
    spots: [Option<u16>; 2],
    limit: f32,
    /// Под челюстью и спереди шеи: насколько резкий выступ (не впадина) бывает тут у обычных людей.
    ridge: Option<f32>,
}

#[derive(Default)]
pub struct Crease {
    edges: Vec<Edge>,
    spots: Vec<(usize, Vec<usize>)>,
    /// Какие из них под челюстью и насколько там бывает второй подбородок: к краям места сходит на нет.
    throat: Vec<(u16, f32)>,
}

/// Под челюстью и спереди шеи, на нейтральном теле.
fn throat(p: Vec3) -> bool {
    p.y < 6.46 && p.z > 0.25 && p.z < 1.36
}

/// Излом кожи на ребре, в градусах.
fn bend(points: &[Vec3], [a, b, c, d]: [u16; 4]) -> f32 {
    let [a, b, c, d] = [a, b, c, d].map(|i| points[i as usize]);
    let (n, m) = ((b - a).cross(c - a).normalize_or_zero(), (d - a).cross(b - a).normalize_or_zero());
    n.dot(m).clamp(-1.0, 1.0).acos().to_degrees()
}

/// Насколько резко кожа тут выступает наружу. У впадины 0.
fn ridge(points: &[Vec3], ends: [u16; 4]) -> f32 {
    let [a, b, c, d] = ends.map(|i| points[i as usize]);
    if (b - a).cross(c - a).dot(d - a) < 0.0 { bend(points, ends) } else { 0.0 }
}

impl Crease {
    pub fn new(model: &Model) -> Crease {
        let rest = &model.rest;
        let skin = model.part("skin");
        let skin = &model.triangles[skin.start as usize..skin.end as usize];
        // Веки, уши, ноздри внутри и сами губы это тонкие складки, у них свои правила. Тёмное место под подбородком не щель, а обычная кожа.
        let lips: std::collections::HashSet<usize> = model.lips.red().collect();
        let ours = |i: usize| rest[i].y > 5.85 && rest[i].x.abs() < 1.2 && model.masks[i][1] < 90 && model.masks[i][2] < 60 && (model.masks[i][3] > 200 || throat(rest[i])) && !lips.contains(&i);
        let mut near: std::collections::BTreeMap<usize, std::collections::BTreeSet<usize>> = Default::default();
        let mut half: std::collections::HashMap<(u16, u16), u16> = Default::default();
        for t in skin.chunks_exact(3) {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                half.insert((a, b), t[(k + 2) % 3]);
                near.entry(a as usize).or_default().insert(b as usize);
                near.entry(b as usize).or_default().insert(a as usize);
            }
        }
        let spots: Vec<(usize, Vec<usize>)> = near.into_iter().filter(|(i, n)| ours(*i) && n.len() > 3).map(|(i, n)| (i, n.into_iter().collect())).collect();
        let place = |i: u16| spots.binary_search_by_key(&(i as usize), |s| s.0).ok().map(|k| k as u16);
        let mut edges: Vec<Edge> = half.iter().filter(|((a, b), _)| a < b).filter_map(|((a, b), c)| {
            let d = *half.get(&(*b, *a))?;
            let ends = [place(*a), place(*b)];
            // Узкие треугольники поворачиваются от малейшего сдвига, и глазом этого не видно.
            let (p, q) = (rest[*a as usize], rest[*b as usize]);
            let wide = [*c, d].map(|i| (q - p).cross(rest[i as usize] - p).length() / (q - p).length()).into_iter().fold(f32::MAX, f32::min);
            (ends.iter().any(|e| e.is_some()) && wide > 0.012).then_some(Edge { points: [*a, *b, *c, d], spots: ends, limit: 0.0, ridge: (throat(p) && throat(q)).then_some(0.0) })
        }).collect();
        edges.sort_unstable_by_key(|e| e.points);
        for sex in [Sex::Female, Sex::Male] {
            for ancestry in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] {
                let points = shape::young_face(model, &Person { sex, ancestry, age: 28.0, ..Default::default() });
                for e in &mut edges {
                    e.limit = e.limit.max(bend(&points, e.points));
                    e.ridge = e.ridge.map(|own| own.max(ridge(&points, e.points)));
                }
            }
        }
        edges.iter_mut().for_each(|e| e.limit += MORE);
        let ramp = |from: f32, to: f32, x: f32| { let t = ((x - from) / (to - from)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
        let bag = |p: Vec3| ramp(5.88, 6.06, p.y) * ramp(6.46, 6.36, p.y) * ramp(0.28, 0.46, p.z) * ramp(1.30, 1.12, p.z) * ramp(0.80, 0.55, p.x.abs());
        let throat = (0..spots.len() as u16).map(|k| (k, rest[spots[k as usize].0])).filter(|(_, p)| throat(*p)).map(|(k, p)| (k, bag(p))).collect();
        Crease { edges, spots, throat }
    }

    /// Расправляет слишком резкие изломы. Сдвигается только кожа рядом с ними.
    pub fn iron(&self, points: &mut [Vec3]) {
        self.smooth(points, |points, e| bend(points, e.points) - e.limit);
    }

    /// Кожа под подбородком одна на всё горло и обвисает вместе с соседней. Старость тянула вниз один ряд сетки, и он торчал клином.
    /// `young`: какой она была до старости.
    pub fn sag_together(&self, young: &[Vec3], points: &mut [Vec3]) {
        self.ease(points, 8, |points, i, near, _| near.iter().map(|k| points[*k] - young[*k]).sum::<Vec3>() / near.len() as f32 - (points[i] - young[i]));
    }

    /// Второй подбородок это круглый мешок. На его краю сходились самые частые ряды сетки, и край был острым. `fat`: 0 у стройных, 1 у полных.
    pub fn round_bag(&self, points: &mut [Vec3], fat: f32) {
        if fat <= 0.0 { return; }
        self.ease(points, BAG, |points, i, near, bag| (near.iter().map(|k| points[*k]).sum::<Vec3>() / near.len() as f32 - points[i]) * bag * fat);
        self.smooth(points, |points, e| e.ridge.map_or(0.0, |own| ridge(points, e.points) - (own + 8.0).max(ROUND)));
    }

    /// Сдвигает кожу под подбородком на половину того, что скажет `pull`, и так несколько раз.
    fn ease(&self, points: &mut [Vec3], rounds: usize, pull: impl Fn(&[Vec3], usize, &[usize], f32) -> Vec3) {
        for _ in 0..rounds {
            let shift: Vec<(usize, Vec3)> = self.throat.iter().map(|(k, bag)| {
                let (i, near) = &self.spots[*k as usize];
                (*i, 0.5 * pull(points, *i, near, *bag))
            }).collect();
            shift.into_iter().for_each(|(i, d)| points[i] += d);
        }
    }

    /// `more`: на сколько градусов тут резче, чем можно.
    fn smooth(&self, points: &mut [Vec3], more: impl Fn(&[Vec3], &Edge) -> f32) {
        let mut sharp = vec![0.0f32; self.spots.len()];
        for _ in 0..ROUNDS {
            sharp.fill(0.0);
            let mut calm = true;
            for e in &self.edges {
                let more = more(points, e);
                if more > 0.0 {
                    calm = false;
                    for k in e.spots.into_iter().flatten() {
                        sharp[k as usize] = sharp[k as usize].max((0.25 + more / 40.0).min(0.7));
                    }
                }
            }
            if calm {
                return;
            }
            let shift: Vec<(usize, Vec3)> = self.spots.iter().zip(&sharp).filter(|(_, s)| **s > 0.0)
                .map(|((i, near), s)| (*i, (near.iter().map(|k| points[*k]).sum::<Vec3>() / near.len() as f32 - points[*i]) * *s)).collect();
            shift.into_iter().for_each(|(i, d)| points[i] += d);
        }
    }

    /// На сколько градусов кожа гнётся резче предела в самом плохом месте. У самой кромки губ и век второй конец ребра стоит на месте,
    /// и до конца там не расправить: эти рёбра не в счёт.
    #[cfg(test)]
    fn worst(&self, points: &[Vec3]) -> f32 {
        self.edges.iter().filter(|e| e.spots.iter().all(|s| s.is_some())).map(|e| bend(points, e.points) - e.limit).fold(f32::MIN, f32::max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use genofond_core::{Group, Slider, random::Random};

    /// Второй подбородок полных стариков висел острым клином. У живых это круглый мешок.
    #[test]
    fn a_double_chin_hangs_as_a_round_bag() {
        let model = Model::load();
        for (sex, age, weight) in [(Sex::Male, 78.0, 88.0), (Sex::Male, 90.0, 80.0), (Sex::Female, 78.0, 90.0), (Sex::Male, 60.0, 100.0), (Sex::Female, 65.0, 75.0)] {
            let shape = shape::Shape::new(&model, &Person { sex, age, weight, ..Default::default() });
            let worst = model.crease.edges.iter().filter_map(|e| Some((ridge(&shape.points, e.points) - (e.ridge? + 8.0).max(ROUND), e.points)))
                .filter(|(_, ends)| ends[..2].iter().all(|i| model.rest[*i as usize].x.abs() < 0.45)).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
            assert!(worst.0 < 14.0, "{sex:?} {age} лет, вес {weight}: под подбородком выступ на {:.0}° острее круглого у {:?}", worst.0, model.rest[worst.1[0] as usize]);
        }
    }

    #[test]
    fn no_sliders_crease_the_face_and_ordinary_faces_are_left_alone() {
        let model = std::env::var("GENOFOND_MODEL").map_or_else(|_| Model::load(), |f| Model::read(&std::fs::read(f).unwrap()));
        let mut random = Random::new(5);
        let (mut touched, mut bad) = (0, 0);
        for i in 0..60 {
            let mut p = random.person();
            p.age = 25.0;
            let mut points = shape::young_face(&model, &p);
            let before = points.clone();
            model.crease.iron(&mut points);
            touched += (before.iter().zip(&points).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max) > 0.02) as usize;
            for s in Slider::ALL.into_iter().filter(|s| matches!(s.info().group, Group::Face | Group::Eyes | Group::Brows | Group::Nose | Group::Mouth)) {
                if random.next() % 5 < 2 { p.set(s, if i % 2 == random.next() as usize % 2 { 0.0 } else { 100.0 }); }
            }
            let mut points = shape::young_face(&model, &p);
            model.crease.iron(&mut points);
            bad += (model.crease.worst(&points) > 25.0) as usize;
            let w = model.crease.edges.iter().map(|e| (bend(&points, e.points) - e.limit, e.points)).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
            if w.0 > 12.0 { println!("лицо {i}: {:?} {:.0}° сверх {:?}", p.sex, w.0, model.rest[w.1[0] as usize]); }
        }
        assert!(touched < 6, "страховка тронула {touched} обычных лиц из 60");
        assert!(bad < 3, "у {bad} лиц из 60 кожа осталась изломанной");
    }
}
