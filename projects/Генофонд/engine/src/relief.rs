//! Предел рельефа. Размеры лица держит `ruler`, но и при нормальных размерах несколько ползунков вместе
//! ломают кожу между ними: скулу тянет наружу, щёку под ней внутрь, и выходит острый козырёк.
//!
//! Правило то же, что и у размеров: один ползунок действует целиком, ослабляется только сумма. Для каждой
//! точки знаем, насколько резко её отделяет от соседей самый сильный из ползунков. Если все вместе
//! отделяют её сильнее, разглаживаем сдвиг, пока он не станет таким. Обычные лица не меняются вовсе.

use crate::model::Morph;
use crate::shape::AGING;
use genofond_core::{Group, Slider};
use glam::Vec3;

/// Насколько сумма может быть резче самого сильного ползунка, и запас в десятках сантиметров.
const MORE: f32 = 1.05;
const SPARE: f32 = 0.004;
const ROUNDS: usize = 24;

pub struct Relief {
    points: Vec<Place>,
}

struct Place {
    index: usize,
    near: Vec<usize>,
    /// Самая резкая перемена рельефа от одного ползунка.
    limit: f32,
}

/// Ползунки, которые двигают кожу лица и головы.
pub fn shapes_face(s: Slider) -> bool {
    !AGING.contains(&s) && (matches!(s.info().group, Group::Face | Group::Eyes | Group::Brows | Group::Nose | Group::Mouth) || s == Slider::FaceFat)
}

impl Relief {
    /// `reach`: какая доля хода есть у ползунка с каждой стороны.
    pub fn new(rest: &[Vec3], skin: &[u16], masks: &[[u8; 4]], sliders: &[[Morph; 2]], reach: impl Fn(Slider, usize) -> f32) -> Relief {
        // Веки, уши и нутро рта это тонкие складки, у них свои правила.
        let ours = |i: usize| rest[i].y > 6.02 && rest[i].x.abs() < 1.2 && masks[i][1] < 90 && masks[i][2] < 60 && masks[i][3] > 200;
        let mut near: Vec<Vec<usize>> = vec![vec![]; rest.len()];
        for t in skin.chunks_exact(3) {
            for k in 0..3 {
                let (a, b) = (t[k] as usize, t[(k + 1) % 3] as usize);
                near[a].push(b);
                near[b].push(a);
            }
        }
        near.iter_mut().for_each(|n| { n.sort_unstable(); n.dedup(); });
        let mut points: Vec<Place> = near.into_iter().enumerate().filter(|(i, n)| ours(*i) && n.len() > 3)
            .map(|(index, near)| Place { index, near, limit: 0.0 }).collect();
        let mut moved = vec![Vec3::ZERO; rest.len()];
        for s in Slider::ALL.into_iter().filter(|s| shapes_face(*s)) {
            for (side, morph) in sliders[s as usize].iter().enumerate() {
                let k = reach(s, side);
                morph.iter().for_each(|(i, d)| moved[*i as usize] = *d * k);
                points.iter_mut().for_each(|p| p.limit = p.limit.max(p.bend(&moved).length()));
                morph.iter().for_each(|(i, _)| moved[*i as usize] = Vec3::ZERO);
            }
        }
        points.iter_mut().for_each(|p| p.limit = p.limit * MORE + SPARE);
        Relief { points }
    }

    /// Разглаживает сдвиги лица там, где вместе они резче, чем бывает от одного ползунка.
    pub fn calm(&self, moved: &mut [Vec3]) {
        let mut busy: Vec<&Place> = self.points.iter().filter(|p| p.bend(moved).length() > p.limit).collect();
        for _ in 0..ROUNDS {
            if busy.is_empty() {
                return;
            }
            for p in &busy {
                let bend = p.bend(moved);
                let sharp = bend.length();
                if sharp > p.limit {
                    moved[p.index] -= bend * (1.0 - p.limit / sharp) * 0.8;
                }
            }
            // Разгладив точку, немного сдвигаем перемену на соседей: проверяем всех заново.
            busy = self.points.iter().filter(|p| p.bend(moved).length() > p.limit).collect();
        }
    }

    /// Во сколько раз рельеф резче предела в самом плохом месте.
    #[cfg(test)]
    fn worst(&self, moved: &[Vec3]) -> f32 {
        self.points.iter().map(|p| p.bend(moved).length() / p.limit).fold(0.0, f32::max)
    }
}

impl Place {
    /// Насколько сдвиг точки отличается от сдвига соседей: это и есть перемена рельефа.
    fn bend(&self, moved: &[Vec3]) -> Vec3 {
        moved[self.index] - self.near.iter().map(|i| moved[*i]).sum::<Vec3>() / self.near.len() as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Model;
    use genofond_core::{Person, random::Random};

    /// Сдвиги лица от ползунков, как их складывает `Shape::new`.
    fn moved(model: &Model, p: &Person) -> Vec<Vec3> {
        let v = model.ruler.effective(p, &model.rest).0;
        let mut out = vec![Vec3::ZERO; model.rest.len()];
        for s in Slider::ALL.into_iter().filter(|s| shapes_face(*s)) {
            let v = v[s as usize];
            model.sliders[s as usize][(v > 0.0) as usize].iter().for_each(|(i, d)| out[*i as usize] += *d * v.abs());
        }
        out
    }

    #[test]
    fn no_set_of_sliders_breaks_the_skin() {
        let model = Model::load();
        let mut random = Random::new(21);
        for i in 0..60 {
            let mut p = random.person();
            if i % 2 == 0 {
                for s in Slider::ALL.into_iter().filter(|s| shapes_face(*s)) {
                    p.set(s, if random.next() % 2 == 0 { 0.0 } else { 100.0 });
                }
            }
            let mut face = moved(&model, &p);
            model.relief.calm(&mut face);
            let worst = model.relief.worst(&face);
            assert!(worst < 1.35, "рельеф резче предела в {worst:.2} раза");
        }
    }

    #[test]
    fn one_slider_and_ordinary_faces_stay_as_they_are() {
        let model = Model::load();
        let mut random = Random::new(22);
        let change = |p: &Person| {
            let before = moved(&model, p);
            let mut after = before.clone();
            model.relief.calm(&mut after);
            before.iter().zip(&after).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max) * 100.0
        };
        for s in Slider::ALL.into_iter().filter(|s| shapes_face(*s)) {
            for v in [0.0, 100.0] {
                let mut p = Person::default();
                p.set(s, v);
                assert!(change(&p) < 0.05, "{} {v}: изменился на {:.2} мм", s.info().name, change(&p));
            }
        }
        let touched = (0..100).filter(|_| change(&random.person()) > 0.3).count();
        assert!(touched < 6, "предел тронул {touched} обычных лиц из 100");
    }
}
