//! Кожа у плечевого сустава. Тело сделано с разведёнными руками, а живёт с опущенными. Когда кости просто поворачивают кожу, она у
//! подмышки сминается и тонет в торсе («вдавливаются в торс или сминаются сильно», владелец, 29.12). Поэтому расправляем её уже в той
//! позе, в которой рука висит: крупную форму ведём плавно, а мелкий рельеф поверх неё остаётся своим. Одежде это нужно так же.

use crate::model::Model;
use crate::pose;
use glam::{Mat4, Vec3};

/// Сколько раз усредняем соседей: столько ребёр сетки занимает переход от туловища к руке.
const STEPS: usize = 14;

/// Бок от середины рёбер до подмышки: сколько на нём высот и на сколько он обязан расширяться кверху. У живых там широчайшая мышца, и бок
/// идёт клином до самой подмышки. С опущенной рукой кожа под ней втягивалась, и рёбра выходили бочкой (владелец, 29.12).
const FLOORS: usize = 24;
const WEDGE: f32 = 0.09;

struct Spot {
    index: u32,
    /// Насколько точка принадлежит боку туловища: 1 ровно сбоку, 0 спереди и сзади.
    side: f32,
    /// Насколько здесь правим: 1 у сустава, 0 на краю.
    share: f32,
    /// Какую долю мелкого рельефа убрать: у самых краёв подмышки это не рельеф, а складки.
    calm: f32,
    near: Vec<u32>,
}

/// Точка ткани и точки кожи под ней с весами: ткань едет туда же, куда кожа. Когда ткань расправлялась сама, лямка отходила от плеча на
/// сантиметр и торчала погоном.
struct Thread {
    index: u32,
    under: [(u32, f32); 4],
}

pub struct JointSkin {
    /// Кожа у плеч, соседи записаны местами в этом же списке.
    skin: Vec<Spot>,
    cloth: Vec<Thread>,
}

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

/// Насколько раздвинуть бока на каждой высоте, справа и слева.
struct Flanks {
    low: f32,
    step: f32,
    push: [[f32; FLOORS]; 2],
}

impl Flanks {
    /// `skin`: точки кожи в позе с опущенной рукой. `slim`: 1 у стройного, 0 у полного, у которого бока шире груди.
    fn new(spots: &[Spot], rest: &[Vec3], skin: &[Vec3], slim: f32) -> Flanks {
        let place = |s: &Spot| rest[s.index as usize];
        let flank = |s: &Spot| s.side > 0.05 && place(s).x.abs() < 1.95 && place(s).y < 4.50;
        // Где в этой позе стоят середина рёбер и подмышка.
        let level = |from: f32, to: f32| {
            let near: Vec<f32> = spots.iter().zip(skin).filter(|(s, _)| flank(s) && (from..to).contains(&place(s).y)).map(|(_, p)| p.y).collect();
            near.iter().sum::<f32>() / near.len().max(1) as f32
        };
        let (low, high) = (level(2.90, 3.10), level(3.95, 4.20));
        let step = (high - low).max(0.2) / (FLOORS - 1) as f32;
        let mut wide = [[0.0f32; FLOORS]; 2];
        for (k, s) in spots.iter().enumerate().filter(|(_, s)| flank(s)) {
            for &n in s.near.iter().filter(|n| **n as usize > k && flank(&spots[**n as usize])) {
                let (a, b) = (skin[k], skin[n as usize]);
                let (a, b) = if a.y < b.y { (a, b) } else { (b, a) };
                for r in (((a.y - low) / step).ceil().max(0.0) as usize)..FLOORS {
                    let h = low + step * r as f32;
                    if h > b.y { break; }
                    let x = a.x + (b.x - a.x) * (h - a.y) / (b.y - a.y).max(1e-5);
                    let row = &mut wide[(x < 0.0) as usize][r];
                    *row = row.max(x.abs());
                }
            }
        }
        let push = wide.map(|line| {
            let mut push = [0.0f32; FLOORS];
            let mut want = line[0];
            for r in 1..FLOORS {
                want += WEDGE * step;
                if line[r] > want { want = line[r]; }
                push[r] = if line[r] > 0.0 { (want - line[r]).min(0.25) * slim } else { push[r - 1] };
            }
            // Плавно: ни начала, ни конца этой прибавки на боку не видно.
            for _ in 0..6 { push = std::array::from_fn(|r| 0.25 * push[r.saturating_sub(1)] + 0.5 * push[r] + 0.25 * push[(r + 1).min(FLOORS - 1)]); }
            push
        });
        Flanks { low, step, push }
    }

    /// Сдвиг точки `p`, которая стоит в этой позе.
    fn shift(&self, s: &Spot, p: Vec3) -> Vec3 {
        let row = (p.y - self.low) / self.step;
        // Выше подмышки прибавка сходит на нет.
        let fade = 1.0 - ramp(FLOORS as f32 - 1.0, FLOORS as f32 + 6.0, row);
        let row = row.clamp(0.0, FLOORS as f32 - 1.001);
        let line = &self.push[(p.x < 0.0) as usize];
        Vec3::X * p.x.signum() * (line[row as usize] + (line[row as usize + 1] - line[row as usize]) * row.fract()) * s.side * fade
    }
}

impl JointSkin {
    pub fn new(rest: &[Vec3], parts: &[&[u16]]) -> JointSkin {
        let sheet = |triangles: &[u16]| -> Vec<Spot> {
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
            ids.iter().map(|i| {
                let mut own = rim.get(i).unwrap_or(&near[i]).clone();
                own.sort_unstable();
                own.dedup();
                let turn = rest[*i as usize].x.abs().atan2(rest[*i as usize].z - 0.30).to_degrees();
                let side = (1.0 - ramp(22.0, 62.0, (turn - 90.0).abs())) * (1.0 - ramp(1.70, 2.10, rest[*i as usize].x.abs())) * (1.0 - ramp(4.40, 4.90, rest[*i as usize].y));
                Spot { index: *i as u32, side, share: share(rest[*i as usize]), calm: calm(rest[*i as usize]), near: own.iter().filter_map(|n| ids.binary_search(n).ok()).map(|n| n as u32).collect() }
            }).collect()
        };
        let skin = sheet(parts[0]);
        let mut worn: Vec<u32> = parts[1..].iter().flat_map(|part| sheet(part)).map(|s| s.index).collect();
        worn.sort_unstable();
        worn.dedup();
        let cloth = worn.into_iter().map(|index| {
            let mut near: Vec<(f32, u32)> = skin.iter().enumerate().map(|(k, s)| (rest[s.index as usize].distance(rest[index as usize]), k as u32)).collect();
            near.select_nth_unstable_by(4, |a, b| a.0.total_cmp(&b.0));
            let all: f32 = near[..4].iter().map(|n| (n.0 + 0.02).powi(-2)).sum();
            Thread { index, under: std::array::from_fn(|k| (near[k].1, (near[k].0 + 0.02).powi(-2) / all)) }
        }).collect();
        JointSkin { skin, cloth }
    }

    /// Расправляет кожу у плеч в позе `bones` и возвращает точки в позу, в которой их хранит модель.
    pub fn mend(&self, model: &Model, bones: &[Mat4], slim: f32, points: &mut [Vec3]) {
        let spots = &self.skin;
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
        let mut goal: Vec<Vec3> = spots.iter().enumerate().map(|(k, s)| {
            // Мелкий рельеф поворачивается вместе с костями, крупная форма берётся из самой позы.
            let detail = turn[k].transform_vector3(own[k] - flat[k]);
            posed[k].lerp(hung[k] + detail * (1.0 - s.calm), s.share)
        }).collect();
        let flanks = Flanks::new(spots, &model.rest, &goal, slim);
        spots.iter().zip(&mut goal).for_each(|(s, p)| *p += flanks.shift(s, *p));
        for (k, s) in spots.iter().enumerate().filter(|(_, s)| s.share > 0.0 || s.side > 0.0) {
            points[s.index as usize] = turn[k].inverse().transform_point3(goal[k]);
        }
        for t in &self.cloth {
            let shift: Vec3 = t.under.iter().map(|(k, w)| (goal[*k as usize] - posed[*k as usize]) * *w).sum();
            if shift.length_squared() > 1e-8 {
                let turn = pose::hold(model, bones, t.index as usize, 0.0);
                points[t.index as usize] = turn.inverse().transform_point3(turn.transform_point3(points[t.index as usize]) + shift);
            }
        }
    }
}
