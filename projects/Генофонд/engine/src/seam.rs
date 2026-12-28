//! Смычка век и губ. Верхняя и нижняя кромки стремятся друг к другу и сходятся ровно в одной
//! линии: без щели между ними и без наезда. Линию считаем для каждого человека заново,
//! потому что ползунки меняют и разрез глаз, и губы.

use glam::Vec3;

/// Кольцо, по которому сходятся веки. Кольца ближе к глазу это толщина века, она прячется за кромкой.
const LID_EDGE: i32 = 3;
/// Какую долю пути закрывает нижнее веко, остальное делает верхнее.
const LOWER_SHARE: f32 = 0.12;

struct Point {
    index: usize,
    /// 0 верхняя сторона, 1 нижняя.
    side: usize,
    ring: i32,
    /// Место вдоль кромки: от внутреннего угла глаза к внешнему или от угла рта до угла.
    u: f32,
    /// Как сильно точка идёт за своей кромкой.
    pull: f32,
}

/// Одно отверстие: глаз или рот.
struct Hole {
    edges: [Vec<(usize, f32)>; 2],
    points: Vec<Point>,
}

pub struct Seams {
    eyes: [Hole; 2],
    mouth: Hole,
}

impl Seams {
    /// `edges`: кромки из заголовка модели, `raw`: по пять чисел на точку.
    pub fn new(edges: &[[Vec<(usize, f32)>; 2]], raw: &[u16]) -> Seams {
        let hole = |k: usize| Hole {
            edges: edges[k].clone(),
            points: raw.chunks_exact(5).filter(|p| p[1] as usize / 2 == k).map(|p| Point {
                index: p[0] as usize, side: p[1] as usize % 2, ring: p[2] as i32 - 16, u: p[3] as f32 / 65535.0, pull: p[4] as f32 / 65535.0,
            }).collect(),
        };
        Seams { eyes: [hole(0), hole(1)], mouth: hole(2) }
    }

    /// Уголки левого глаза: внутренний и внешний.
    pub fn eye_corners(&self) -> (usize, usize) {
        let edge = &self.eyes[0].edges[0];
        (edge[0].0, edge[edge.len() - 1].0)
    }

    /// Сводит губы: щель и наезд делим поровну между верхней и нижней.
    pub fn close_lips(&self, points: &mut [Vec3]) {
        self.mouth.meet(points, 0.0);
    }

    /// Открытые веки не пересекаются: где ползунки свели их внахлёст, разводим до касания.
    pub fn part_lids(&self, points: &mut [Vec3]) {
        self.eyes.iter().for_each(|eye| eye.meet(points, f32::MAX));
    }

    /// На сколько сдвинуть каждую точку, чтобы глаза закрылись. `balls`: центр и радиус каждого глаза.
    pub fn close_eyes(&self, points: &[Vec3], balls: [(Vec3, f32); 2]) -> Vec<Vec3> {
        let mut shut = points.to_vec();
        for (hole, (centre, radius)) in self.eyes.iter().zip(balls) {
            // Кожа века лежит на глазу: ближе к его центру она не опускается.
            let over = |p: Vec3| {
                let d = p - centre;
                centre + d * (radius * 1.07 / d.length().max(1e-4)).max(1.0)
            };
            let meeting = |u: f32| {
                let (up, low) = (hole.edge(points, 0, u), hole.edge(points, 1, u));
                // В углах глаза веки уже сходятся сами, там двигать нечего.
                let mid = low.lerp(up, LOWER_SHARE).with_z(up.z.max(low.z));
                mid.lerp(over(mid), (up.distance(low) / (radius * 0.35)).min(1.0))
            };
            for p in &hole.points {
                let (own, edge, line) = (points[p.index], hole.edge(points, p.side, p.u), meeting(p.u));
                let closed = if p.ring < 0 {
                    own + line - edge
                } else if p.ring <= LID_EDGE {
                    // Толщина века: ложится плашмя за линию встречи.
                    Vec3::new(own.x + line.x - edge.x, line.y, own.z.min(edge.z) + line.z - edge.z)
                } else {
                    let to = own + (line - edge) * p.pull;
                    to.lerp(over(to), p.pull.min(1.0))
                };
                shut[p.index] = closed;
            }
            hole.meet(&mut shut, 0.0);
        }
        shut.iter().zip(points).map(|(a, b)| *a - *b).collect()
    }
}

impl Hole {
    /// Убирает наезд кромок и щель, если она шире `free`. Их точки стоят не напротив друг друга,
    /// поэтому сходимся в несколько проходов.
    fn meet(&self, points: &mut [Vec3], free: f32) {
        for _ in 0..4 {
            let gap: Vec<f32> = self.points.iter().map(|p| self.edge(points, 0, p.u).y - self.edge(points, 1, p.u).y)
                .map(|gap| if gap > 0.0 { (gap - free).max(0.0) } else { gap }).collect();
            for (p, gap) in self.points.iter().zip(gap) {
                points[p.index].y += gap * p.pull * if p.side == 0 { -0.5 } else { 0.5 };
            }
        }
    }

    /// Точка кромки в месте `u`.
    fn edge(&self, points: &[Vec3], side: usize, u: f32) -> Vec3 {
        let line = &self.edges[side];
        let k = line.iter().position(|e| e.1 >= u).unwrap_or(line.len() - 1).max(1);
        let ((a, ua), (b, ub)) = (line[k - 1], line[k]);
        points[a].lerp(points[b], ((u - ua) / (ub - ua).max(1e-6)).clamp(0.0, 1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Model;
    use crate::shape::Shape;
    use genofond_core::random::Random;

    /// Наибольшая щель и наибольший наезд вдоль линии, в миллиметрах.
    fn worst(hole: &Hole, points: &[Vec3]) -> (f32, f32) {
        (0..=60).map(|k| k as f32 / 60.0).fold((0.0, 0.0), |(gap, over), u| {
            let d = (hole.edge(points, 0, u).y - hole.edge(points, 1, u).y) * 100.0;
            (d.max(gap), (-d).max(over))
        })
    }

    #[test]
    fn lids_and_lips_meet_in_one_line() {
        let model = Model::load();
        let mut random = Random::new(11);
        for i in 0..120 {
            let mut p = random.person();
            p.age = (i * 7 % 100) as f32;
            if i % 3 == 0 {
                for s in genofond_core::Slider::ALL {
                    p.set(s, if random.next() % 2 == 0 { 0.0 } else { 100.0 });
                }
            }
            let shape = Shape::new(&model, &p);
            let (gap, over) = worst(&model.seams.mouth, &shape.points);
            assert!(gap < 0.25 && over < 0.25, "губы: щель {gap:.2} мм, наезд {over:.2} мм");
            for part in [0.5, 1.0] {
                let lids: Vec<Vec3> = shape.points.iter().zip(&shape.closing).map(|(p, c)| *p + *c * part).collect();
                for eye in &model.seams.eyes {
                    let (gap, over) = worst(eye, &lids);
                    assert!(over < 0.25, "веки наехали на {over:.2} мм, закрыто на {part}");
                    assert!(part < 1.0 || gap < 0.25, "между веками щель {gap:.2} мм");
                }
            }
        }
    }
}
