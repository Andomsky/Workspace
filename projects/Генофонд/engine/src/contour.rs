//! Контур низа лица. Ползунки челюсти, подбородка и формы лица складываются, и узкий подбородок под широкой челюстью торчал бы
//! отдельным выступом. У людей линия от скулы к подбородку спереди выпуклая, поэтому прогиб на ней заполняем.

use glam::Vec3;

/// Высоты нейтрального лица: от низа подбородка почти до уровня рта, через каждые 4,5 мм. Угол челюсти сюда не входит.
const LOW: f32 = 6.29;
const STEP: f32 = 0.045;
const LEVELS: usize = 9;
/// Уже этого подбородок не бывает: доля полуширины лица на уровне рта, по высотам снизу вверх. Острый, но не клин.
const LEAST: [f32; LEVELS] = [0.0, 0.40, 0.55, 0.66, 0.74, 0.80, 0.0, 0.0, 0.0];
/// Насколько линия может быть вогнута, в десятках сантиметров: 0,4 мм глазом не видно.
const FREE: f32 = 0.004;

struct Spot {
    index: usize,
    /// С какой стороны: 1 левая, −1 правая.
    side: f32,
    level: f32,
    /// Насколько точка принадлежит лицу: под челюстью к шее сходит на нет.
    share: f32,
}

pub struct Contour {
    spots: Vec<Spot>,
    /// Точки самого контура на каждой высоте, слева и справа.
    rows: [Vec<Vec<usize>>; 2],
}

/// Где на этой глубине кончается лицо и начинается низ челюсти. Те же числа в `инструменты/модель/face.py`.
fn edge(z: f32) -> f32 {
    let table = [(0.55, 6.55), (0.65, 6.48), (0.80, 6.55), (0.95, 6.48), (1.10, 6.40), (1.25, 6.34), (1.42, 6.30)];
    let next = table.iter().position(|t| t.0 >= z).unwrap_or(table.len() - 1).max(1);
    let (a, b) = (table[next - 1], table[next]);
    a.1 + (b.1 - a.1) * ((z - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)
}

fn ramp(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Contour {
    /// `skin`: точки кожи без ушей.
    pub fn new(rest: &[Vec3], skin: &[usize]) -> Contour {
        let top = LOW + STEP * (LEVELS - 1) as f32;
        let ours = |i: &&usize| { let p = rest[**i]; p.z > 0.45 && p.x.abs() > 0.02 && p.y > LOW - 0.25 && p.y < top + 0.20 && p.x.abs() < 1.0 };
        let spots = skin.iter().filter(ours).map(|&index| {
            let p = rest[index];
            let share = (1.0 - ramp(0.0, 0.14, edge(p.z) - p.y)) * ramp(0.62, 0.90, p.z) * (1.0 - ramp(top, top + 0.20, p.y));
            Spot { index, side: p.x.signum(), level: ((p.y - LOW) / STEP).clamp(0.0, LEVELS as f32 - 1.0), share }
        }).filter(|s| s.share > 0.0).collect();
        let rows = [1.0f32, -1.0].map(|side| (0..LEVELS).map(|k| {
            let y = LOW + STEP * k as f32;
            skin.iter().copied().filter(|&i| { let p = rest[i]; p.x * side > 0.02 && p.z > 0.86 && p.y > edge(p.z) - 0.015 && (p.y - y).abs() < 0.9 * STEP }).collect()
        }).collect());
        Contour { spots, rows }
    }

    /// Полуширина лица и высота на каждом уровне.
    fn line(&self, points: &[Vec3], side: usize) -> Vec<(f32, f32)> {
        let sign = if side == 0 { 1.0 } else { -1.0 };
        self.rows[side].iter().map(|row| row.iter().map(|&i| (points[i].x * sign, points[i].y)).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((0.0, 0.0))).collect()
    }

    /// Насколько линия прогнута внутрь на каждом уровне: расстояние до натянутой по ней нити.
    fn dents(line: &[(f32, f32)]) -> Vec<f32> {
        let mut hull: Vec<usize> = vec![];
        for i in 0..line.len() {
            while hull.len() > 1 {
                let (a, b) = (line[hull[hull.len() - 2]], line[hull[hull.len() - 1]]);
                if (b.1 - a.1) * (line[i].0 - a.0) - (b.0 - a.0) * (line[i].1 - a.1) < 0.0 { break; }
                hull.pop();
            }
            hull.push(i);
        }
        let mut out = vec![0.0; line.len()];
        for pair in hull.windows(2) {
            let (a, b) = (line[pair[0]], line[pair[1]]);
            for k in pair[0]..=pair[1] {
                let t = ((line[k].1 - a.1) / (b.1 - a.1).max(1e-4)).clamp(0.0, 1.0);
                out[k] = (a.0 + (b.0 - a.0) * t - line[k].0 - FREE).max(0.0);
            }
        }
        let wide = line[line.len() - 1].0;
        for (k, d) in out.iter_mut().enumerate() {
            *d = d.max(LEAST[k] * wide - line[k].0);
        }
        out
    }

    /// Заполняет прогибы. Обычных лиц не касается.
    pub fn fill(&self, points: &mut [Vec3]) {
        for _ in 0..3 {
            let sides = [0, 1].map(|side| { let line = self.line(points, side); let dents = Self::dents(&line); (line, dents) });
            if sides.iter().all(|(_, dents)| dents.iter().all(|d| *d < 0.002)) {
                return;
            }
            for s in &self.spots {
                let (line, dents) = &sides[(s.side < 0.0) as usize];
                let (k, part) = ((s.level as usize).min(LEVELS - 2), s.level - (s.level as usize).min(LEVELS - 2) as f32);
                let (deep, wide) = (dents[k] + (dents[k + 1] - dents[k]) * part, line[k].0 + (line[k + 1].0 - line[k].0) * part);
                points[s.index].x += s.side * deep * ramp(0.25, 0.90, points[s.index].x * s.side / wide.max(0.05)) * s.share;
            }
        }
    }

    /// Полуширина лица чуть ниже линии рта.
    pub fn at_mouth(&self, points: &[Vec3]) -> f32 {
        (0..2).map(|side| self.line(points, side)[LEVELS - 1].0).sum::<f32>() / 2.0
    }

    /// Самый глубокий прогиб линии от челюсти к подбородку, в десятках сантиметров.
    #[cfg(test)]
    pub fn worst(&self, points: &[Vec3]) -> f32 {
        (0..2).flat_map(|side| Self::dents(&self.line(points, side))).fold(0.0, f32::max)
    }
}
