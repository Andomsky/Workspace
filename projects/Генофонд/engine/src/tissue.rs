//! Мягкие ткани лица: сколько их над костью и насколько тянется кожа.
//! Старение двигает кожу только в этих пределах, поэтому череп остаётся на месте.

use glam::Vec3;

/// Толщина тканей в точках черепа, в миллиметрах: средние для взрослых, округлённо.
/// Точки заданы на нейтральном лице, левая половина (x вбок, y вверх, z вперёд).
const DEPTH: [([f32; 3], f32); 32] = [
    ([0.00, 7.85, 1.38], 5.0), ([0.35, 7.85, 1.20], 5.0), ([0.00, 7.50, 1.43], 5.5), ([0.00, 7.39, 1.41], 6.5),
    ([0.00, 7.16, 1.51], 3.0), ([0.00, 7.02, 1.59], 9.0), ([0.15, 7.00, 1.40], 9.5), ([0.00, 6.87, 1.50], 11.5),
    ([0.00, 6.72, 1.52], 12.0), ([0.20, 6.74, 1.38], 12.0), ([0.00, 6.54, 1.42], 11.0), ([0.00, 6.42, 1.42], 11.5),
    ([0.00, 6.30, 1.25], 7.5), ([0.30, 7.55, 1.28], 6.5), ([0.50, 7.38, 1.08], 8.0), ([0.30, 7.20, 1.22], 7.0),
    ([0.42, 7.08, 1.12], 16.0), ([0.68, 7.15, 0.75], 8.0), ([0.45, 6.82, 1.05], 26.0), ([0.50, 6.62, 0.95], 20.0),
    ([0.58, 6.75, 0.70], 18.0), ([0.36, 6.42, 1.10], 11.0), ([0.62, 6.52, 0.50], 13.0), ([0.65, 7.55, 0.85], 11.0),
    ([0.00, 8.44, 0.50], 5.0), ([0.75, 7.90, 0.30], 6.0), ([0.00, 7.60, -0.48], 6.5), ([0.80, 7.15, 0.45], 10.0),
    ([0.00, 6.00, 0.78], 24.0), ([0.50, 6.00, 0.30], 28.0), ([0.28, 7.38, 1.30], 6.0), ([0.00, 6.18, 0.95], 22.0),
];

/// Кожа пожилых рвётся примерно при растяжении на 60%, дальше 45% не тянем. И не сжимаем больше чем вдвое.
pub const STRETCH: (f32, f32) = (0.50, 1.45);

/// Сколько раз расправляем кожу, прежде чем остановиться.
const ROUNDS: u32 = 60;

/// Толщина мягких тканей в этой точке нейтрального лица, в единицах модели (10 см).
pub fn depth(p: Vec3) -> f32 {
    let p = Vec3::new(p.x.abs(), p.y, p.z);
    let (sum, weight) = DEPTH.iter().fold((0.0, 0.0), |(sum, weight), (at, mm)| {
        let w = 1.0 / (p.distance_squared(Vec3::from(*at)) + 0.0004).powi(2);
        (sum + mm * w, weight + w)
    });
    sum / weight / 100.0
}

/// Насколько точка усыхает вместе с тканями. Губы, веки, уши и крылья носа это тонкие складки
/// без кости под ними: если сдвинуть их внутрь, они вывернутся.
pub fn dries(p: Vec3) -> f32 {
    let away = |centre: [f32; 3], radius: [f32; 3]| {
        let d = ((Vec3::new(p.x.abs(), p.y, p.z) - Vec3::from(centre)) / Vec3::from(radius)).length();
        ((d - 0.8) / 0.6).clamp(0.0, 1.0)
    };
    away([0.0, 6.72, 1.40], [0.33, 0.20, 0.40]) * away([0.29, 7.38, 1.15], [0.25, 0.17, 0.35])
        * away([0.82, 7.15, 0.38], [0.22, 0.48, 0.36]) * away([0.0, 7.02, 1.50], [0.24, 0.16, 0.26])
}

/// Кожа головы: какие точки и какие рёбра между ними.
pub struct Skin {
    /// Номер точки модели и толщина ткани под ней.
    pub points: Vec<(u16, f32)>,
    pub edges: Vec<[u16; 2]>,
}

impl Skin {
    pub fn new(rest: &[Vec3], triangles: &[u16]) -> Skin {
        let on_head = |i: u16| rest[i as usize].y > 5.6;
        let mut edges: Vec<[u16; 2]> = triangles
            .chunks_exact(3)
            .filter(|t| t.iter().all(|&i| on_head(i)))
            .flat_map(|t| [[t[0], t[1]], [t[1], t[2]], [t[2], t[0]]])
            .map(|[a, b]| [a.min(b), a.max(b)])
            .collect();
        edges.sort_unstable();
        edges.dedup();
        let mut points: Vec<u16> = edges.iter().flatten().copied().collect();
        points.sort_unstable();
        points.dedup();
        Skin { points: points.into_iter().map(|i| (i, depth(rest[i as usize]))).collect(), edges }
    }

    /// Возвращает состарившуюся кожу в пределы: не глубже кости, не дальше, чем тянется.
    /// `lost`: сколько ткани человек потерял ещё до старости, потому что худой.
    pub fn settle(&self, young: &[Vec3], normals: &[Vec3], lost: &[f32], aged: &mut [Vec3]) {
        // Там, где кость близко, кожа почти не скользит.
        let mut loose = vec![0.0f32; aged.len()];
        self.points.iter().for_each(|(i, depth)| loose[*i as usize] = (depth / 0.16).clamp(0.12, 1.0));
        // Круг, в котором точка двигалась последний раз. Дальше смотрим только рёбра возле таких точек:
        // почти вся кожа успокаивается сразу, а складкам у век нужно много кругов.
        let mut last = vec![0u32; aged.len()];
        for round in 1..=ROUNDS {
            for k in 0..self.edges.len() {
                let [a, b] = self.edges[if round % 2 == 1 { k } else { self.edges.len() - 1 - k }];
                let (a, b) = (a as usize, b as usize);
                if last[a].max(last[b]) + 1 < round {
                    continue;
                }
                let rest = young[a].distance(young[b]).max(1e-5);
                let (d, now) = (aged[b] - aged[a], aged[a].distance(aged[b]).max(1e-6));
                let allowed = now.clamp(rest * STRETCH.0, rest * STRETCH.1);
                if allowed != now {
                    let share = loose[a] / (loose[a] + loose[b]);
                    let fix = d * ((now - allowed) / now);
                    aged[a] += fix * share;
                    aged[b] -= fix * (1.0 - share);
                    (last[a], last[b]) = (round, round);
                }
            }
            for (i, depth) in &self.points {
                let i = *i as usize;
                if round > 1 && last[i] != round {
                    continue;
                }
                let inward = (young[i] - aged[i]).dot(normals[i]);
                let room = (depth * 0.85 - lost[i]).max(depth * 0.10);
                if inward > room {
                    aged[i] += normals[i] * (inward - room);
                    last[i] = round;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cheeks_are_soft_and_the_forehead_is_not() {
        let mm = |x, y, z| depth(Vec3::new(x, y, z)) * 100.0;
        assert!(mm(0.0, 7.85, 1.38) < 6.0);
        assert!(mm(0.45, 6.82, 1.05) > 20.0);
        assert!((mm(0.42, 7.08, 1.12) - mm(-0.42, 7.08, 1.12)).abs() < 1e-4, "лицо симметрично");
    }
}
