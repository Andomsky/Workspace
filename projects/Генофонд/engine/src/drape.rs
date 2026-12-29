//! Натяжение ткани. Она лежит на коже, а кожа у полных собирается в складки: между животом и бедром,
//! в паху, под грудью. Ткань в складку не уходит, она натягивается над ней. Поэтому во впадинах
//! поднимаем её до соседей, а выпуклые места не трогаем.

use glam::Vec3;

pub struct Taut {
    /// Точка ткани, насколько она свободна и её соседи. Крайних точек здесь нет: край держится на теле.
    points: Vec<(u32, f32, Vec<u32>)>,
    /// Сколько шагов натягивать: за шаг впадина выравнивается на расстояние одного ребра сетки.
    steps: usize,
    /// Сколько раз потом разгладить саму сетку: у толстой ткани мелкого рельефа тела не видно.
    even: usize,
}

impl Taut {
    /// `triangles`: углы треугольников ткани. `edge`: как далеко точка от края. Около края ткань ещё
    /// лежит на теле, иначе под поясом выходила бы полочка.
    pub fn new(triangles: &[u16], steps: usize, even: usize, edge: impl Fn(usize) -> f32) -> Taut {
        let mut near: std::collections::BTreeMap<u32, Vec<u32>> = Default::default();
        let mut edges: std::collections::HashMap<(u16, u16), usize> = Default::default();
        for t in triangles.chunks_exact(3) {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                *edges.entry((a.min(b), a.max(b))).or_default() += 1;
                near.entry(a as u32).or_default().push(b as u32);
                near.entry(b as u32).or_default().push(a as u32);
            }
        }
        for (a, b) in edges.into_iter().filter(|e| e.1 == 1).map(|e| e.0) {
            near.remove(&(a as u32));
            near.remove(&(b as u32));
        }
        Taut { steps, even, points: near.into_iter().map(|(p, mut n)| { n.sort(); n.dedup(); (p, (edge(p as usize) / 0.2).clamp(0.0, 1.0), n) }).filter(|p| p.1 > 0.0).collect() }
    }

    /// Разглаживает ткань целиком, и внутрь тоже: толстая туника мелкого рельефа тела не повторяет. Объём остаётся прежним:
    /// за шагом к соседям идёт чуть больший шаг обратно (Таубин).
    pub fn soften(&self, points: &mut [Vec3], steps: usize) {
        for step in 0..2 * steps {
            let k = if step % 2 == 0 { 0.50 } else { -0.52 };
            let shift: Vec<Vec3> = self.points.iter()
                .map(|(p, free, near)| (near.iter().map(|n| points[*n as usize]).sum::<Vec3>() / near.len() as f32 - points[*p as usize]) * k * *free).collect();
            self.points.iter().zip(shift).for_each(|((p, ..), d)| points[*p as usize] += d);
        }
    }

    /// Поднимает ткань над впадинами. Наружу она уходит только по своей нормали.
    pub fn pull(&self, points: &mut [Vec3], normals: &[Vec3]) {
        for _ in 0..self.steps {
            let lift: Vec<f32> = self.points.iter().map(|(p, free, near)| {
                let p = *p as usize;
                let middle = near.iter().map(|n| points[*n as usize]).sum::<Vec3>() / near.len() as f32;
                (middle - points[p]).dot(normals[p]).max(0.0) * free
            }).collect();
            for ((p, ..), d) in self.points.iter().zip(lift) {
                points[*p as usize] += normals[*p as usize] * d * 0.8;
            }
        }
        for _ in 0..self.even {
            let shift: Vec<Vec3> = self.points.iter().map(|(p, free, near)| {
                let d = near.iter().map(|n| points[*n as usize]).sum::<Vec3>() / near.len() as f32 - points[*p as usize];
                // Только вдоль ткани и наружу: внутри тело.
                (d - normals[*p as usize] * d.dot(normals[*p as usize]).min(0.0)) * 0.5 * *free
            }).collect();
            self.points.iter().zip(shift).for_each(|((p, ..), d)| points[*p as usize] += d);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Лист с канавкой посередине: канавка выравнивается, ровные места и край остаются.
    #[test]
    fn cloth_spans_a_groove_and_keeps_the_rest() {
        const N: usize = 13;
        let at = |x: usize, y: usize| (y * N + x) as u16;
        let mut triangles = vec![];
        for y in 0..N - 1 {
            for x in 0..N - 1 {
                triangles.extend([at(x, y), at(x + 1, y), at(x + 1, y + 1), at(x, y), at(x + 1, y + 1), at(x, y + 1)]);
            }
        }
        let depth = |x: usize| if x == N / 2 { -1.0 } else { 0.0 };
        let mut points: Vec<Vec3> = (0..N * N).map(|i| Vec3::new((i % N) as f32, (i / N) as f32, depth(i % N))).collect();
        let before = points.clone();
        Taut::new(&triangles, 14, 0, |_| 9.0).pull(&mut points, &vec![Vec3::Z; N * N]);
        let middle = points[at(N / 2, N / 2) as usize].z;
        assert!(middle > -0.35, "канавка осталась глубокой: {middle}");
        assert!(points.iter().all(|p| p.z < 1e-3), "ткань нигде не поднялась выше ровного места");
        assert_eq!(points[at(N / 2, 0) as usize], before[at(N / 2, 0) as usize], "край держится на теле");
    }
}
