//! Живот как тяжёлый мягкий мешок. Костей внутри нет, только жир, кишки и кровь, поэтому сам он
//! не держится: верх закреплён под рёбрами, низ у ремня, а форму выбирает тяжесть.
//!
//! Кожа гибкая, содержимое давит на неё тем сильнее, чем ниже. Для гибкой стенки давление это
//! кривизна: стенка гнётся сильнее там, где давит сильнее. Поэтому большой живот всегда круглится
//! внизу, а наверху почти прямой. `firm` говорит, насколько давит уже наверху: у тугого «пивного»
//! живота давит везде (он шарообразный), у мягкого только ниже какой-то глубины (он висит).

use glam::{DVec3, Vec2};

/// Точек на кривой от складки (0) до рёбер (последняя), через равное расстояние по коже.
pub const POINTS: usize = 33;
/// Площадь живота в долях квадрата его высоты.
const AREAS: [f64; 8] = [0.0, 0.06, 0.12, 0.20, 0.30, 0.45, 0.65, 0.95];
/// Тугость: сверху вниз от тугого к совсем обвисшему.
const FIRMS: [f64; 7] = [1.0, 0.3, 0.0, -0.2, -0.4, -0.6, -0.8];
const STEPS: usize = (POINTS - 1) * 2;

pub type Curve = [Vec2; POINTS];

/// Готовые формы: складка в (0, 0), рёбра в (0, 1).
pub struct Sacks(Vec<[Curve; FIRMS.len()]>);

/// Путь кожи от рёбер вниз при начальном наклоне `p.x`, жёсткости `p.y` и длине `p.z`.
fn path(p: DVec3, firm: f64) -> [(f64, f64); STEPS + 1] {
    let step = p.z / STEPS as f64;
    let bend = |y: f64| p.y * (1.0 - y + firm).max(0.0);
    let (mut x, mut y, mut lean) = (0.0, 1.0, p.x);
    let mut out = [(x, y); STEPS + 1];
    for spot in &mut out[1..] {
        let middle = y - 0.5 * step * (lean - 0.25 * step * bend(y)).cos();
        let mean = lean - 0.5 * step * bend(middle);
        x += step * mean.sin();
        y -= step * mean.cos();
        lean -= step * bend(middle);
        *spot = (x, y);
    }
    out
}

fn area(path: &[(f64, f64)]) -> f64 {
    path.windows(2).map(|w| 0.5 * (w[0].0 + w[1].0) * (w[0].1 - w[1].1)).sum()
}

impl Sacks {
    pub fn new() -> Sacks {
        Sacks(AREAS.map(|area| Self::row(area).unwrap_or_else(|| panic!("живот площадью {area} не посчитался"))).to_vec())
    }

    /// Все тугости для одной площади: начинаем с дуги окружности и понемногу отпускаем кожу.
    fn row(want: f64) -> Option<[Curve; FIRMS.len()]> {
        let straight: Curve = std::array::from_fn(|k| Vec2::new(0.0, k as f32 / (POINTS - 1) as f32));
        let mut out = [straight; FIRMS.len()];
        if want == 0.0 {
            return Some(out);
        }
        let (mut low, mut high) = (1e-3, 6.2f64);
        for _ in 0..50 {
            let angle = 0.5 * (low + high);
            let size = (angle - angle.sin()) / (8.0 * (angle / 2.0).sin().powi(2));
            if size < want { low = angle } else { high = angle }
        }
        let radius = 0.5 / (low / 2.0).sin();
        let mut firm = 6.0;
        let mut p = DVec3::new(low / 2.0, 1.0 / radius / (firm + 0.5), radius * low);
        for (k, goal) in FIRMS.iter().enumerate() {
            // Маленький живот кожу не растягивает, поэтому и висеть ему не на чем.
            let goal = goal.max(0.1 - 3.0 * want);
            while firm > goal {
                let next = (firm - 0.1 - 0.35 * (firm + 0.2).max(0.0)).max(goal);
                // Чем меньше давит наверху, тем сильнее должна гнуться стенка внизу.
                p.y *= (firm + 1.3) / (next + 1.3);
                firm = next;
                p = solve(p, firm, want)?;
            }
            let full = path(p, firm);
            out[k] = std::array::from_fn(|i| { let (x, y) = full[STEPS - 2 * i]; Vec2::new(x as f32, y as f32) });
        }
        Some(out)
    }

    /// Форма живота такой площади и тугости.
    pub fn at(&self, area: f32, firm: f32) -> Curve {
        let place = |table: &[f64], x: f32, down: bool| {
            let x = x as f64;
            let k = table.iter().position(|t| if down { *t <= x } else { *t >= x }).unwrap_or(table.len() - 1).max(1);
            (k - 1, ((x - table[k - 1]) / (table[k] - table[k - 1])).clamp(0.0, 1.0) as f32)
        };
        let ((a, along), (f, across)) = (place(&AREAS, area, false), place(&FIRMS, firm, true));
        std::array::from_fn(|i| {
            let row = |a: usize| self.0[a][f][i].lerp(self.0[a][f + 1][i], across);
            row(a).lerp(row(a + 1), along)
        })
    }
}

/// Подбирает наклон, жёсткость и длину кожи так, чтобы кривая пришла к складке и вместила весь живот.
fn solve(mut p: DVec3, firm: f64, want: f64) -> Option<DVec3> {
    let miss = |p: DVec3| {
        let path = path(p, firm);
        let end = path[STEPS];
        DVec3::new(end.0, end.1, area(&path) - want)
    };
    for _ in 0..40 {
        let now = miss(p);
        if now.abs().max_element() < 1e-5 {
            return Some(p);
        }
        const D: f64 = 1e-5;
        let slope = glam::DMat3::from_cols((miss(p + DVec3::X * D) - now) / D, (miss(p + DVec3::Y * D) - now) / D, (miss(p + DVec3::Z * D) - now) / D);
        let change = slope.inverse() * -now;
        p += change * (0.4 / change.abs().max_element()).min(1.0);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Центр тяжести и самое выпуклое место.
    fn look(curve: &Curve) -> (f32, f32, f32) {
        let (mut sum, mut weight) = (0.0, 0.0);
        for w in curve.windows(2) {
            let part = 0.5 * (w[0].x + w[1].x) * (w[1].y - w[0].y);
            sum += part * 0.5 * (w[0].y + w[1].y);
            weight += part;
        }
        let far = curve.iter().copied().max_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
        (weight, sum / weight, far.y)
    }

    #[test]
    fn a_slack_belly_keeps_its_volume_and_sinks() {
        let sacks = Sacks::new();
        for size in [0.10, 0.25, 0.5, 0.8] {
            let mut last = (0.6, 0.6);
            for firm in [1.0, 0.2, -0.1, -0.35, -0.55, -0.8] {
                let (area, middle, far) = look(&sacks.at(size, firm));
                assert!((area - size).abs() < 0.06 * size + 0.002, "площадь {area} вместо {size} при тугости {firm}");
                assert!(middle < last.0 + 1e-3 && far < last.1 + 1e-3, "тяжесть не тянет живот вниз: {middle} {far} после {last:?}");
                assert!(middle < 0.51 && far < 0.51, "самое выпуклое место выше середины: {far}");
                last = (middle, far);
            }
        }
    }

    #[test]
    fn the_wall_never_stands_level() {
        // Верхняя стенка живота, который может быть у человека, не ближе 25 градусов к горизонтали.
        let sacks = Sacks::new();
        for size in [0.1, 0.2, 0.3, 0.4] {
            for firm in [0.3, 0.0, -0.3, -0.6] {
                let curve = sacks.at(size, firm);
                let far = curve.iter().enumerate().max_by(|a, b| a.1.x.total_cmp(&b.1.x)).unwrap().0;
                for w in curve[far..].windows(2) {
                    let lean = (w[1].y - w[0].y).atan2((w[1].x - w[0].x).abs()).to_degrees();
                    assert!(lean > 25.0, "полочка под {lean:.0} градусов при площади {size}, тугости {firm}");
                }
            }
        }
    }
}
