//! Линейка: мерит лицо в миллиметрах и не даёт ползункам вместе выйти за анатомию.
//! По одному ползунки безобидны, но они складываются: ширину носа меняют и сам нос, и ноздри,
//! и ширина головы. Поэтому следим за итоговым размером, а не за каждым ползунком.

use crate::model::Morph;
use genofond_core::race::LIMIT;
use genofond_core::{COUNT, Person, Size, Slider};
use glam::Vec3;

/// Размер это сумма координат нескольких точек с весами.
struct Rule {
    size: Size,
    terms: Vec<(usize, Vec3)>,
    /// Сколько миллиметров добавляет каждый ползунок на нижнем и верхнем краю.
    by_slider: Vec<[f32; 2]>,
}

pub struct Ruler {
    rules: Vec<Rule>,
}

/// Точки лица (левая половина): переносица, под носом, подбородок и так далее.
const NASION: [f32; 3] = [0.0, 7.39, 1.41];
const SUBNASAL: [f32; 3] = [0.0, 6.93, 1.50];
const CHIN_LOW: [f32; 3] = [0.0, 6.30, 1.25];
const CHIN_FRONT: [f32; 3] = [0.0, 6.42, 1.42];
const CHEEK: [f32; 3] = [0.70, 7.12, 0.70];
const JAW: [f32; 3] = [0.62, 6.52, 0.45];
const TEMPLE: [f32; 3] = [0.60, 7.62, 0.95];
const NOSTRIL: [f32; 3] = [0.17, 7.00, 1.38];
const NOSE_TIP: [f32; 3] = [0.0, 7.02, 1.59];
const NOSE_SIDE: [f32; 3] = [0.33, 7.12, 1.20];
const EYE_INNER: [f32; 3] = [0.145, 7.36, 1.28];
const EYE_OUTER: [f32; 3] = [0.445, 7.375, 1.12];
const MOUTH_CORNER: [f32; 3] = [0.215, 6.75, 1.36];

impl Ruler {
    pub fn new(rest: &[Vec3], skin: &[u16], masks: &[[u8; 4]], sliders: &[[Morph; 2]]) -> Ruler {
        let mut face: Vec<usize> = skin.iter().map(|i| *i as usize).filter(|&i| rest[i].y > 6.0 && rest[i].x > -0.02).collect();
        face.sort_unstable();
        face.dedup();
        // Среднее по четырём ближайшим точкам: одна точка могла бы оказаться неподвижной.
        let near = |at: [f32; 3], axis: Vec3| -> Vec<(usize, Vec3)> {
            let mut ids = face.clone();
            ids.sort_by(|a, b| rest[*a].distance_squared(at.into()).total_cmp(&rest[*b].distance_squared(at.into())));
            ids[..4].iter().map(|&i| (i, axis * 25.0)).collect()
        };
        let mut ear: Vec<usize> = face.iter().copied().filter(|&i| masks[i][2] > 150).collect();
        ear.sort_by(|a, b| rest[*a].y.total_cmp(&rest[*b].y));
        let ends = |ids: &[usize], sign: f32| ids.iter().map(|&i| (i, Vec3::Y * sign * 100.0 / ids.len() as f32)).collect::<Vec<_>>();
        let (x, y, z) = (Vec3::X * 2.0, Vec3::Y, Vec3::Z);
        let rule = |size, parts: Vec<Vec<(usize, Vec3)>>| {
            let terms: Vec<(usize, Vec3)> = parts.concat();
            let effect = |morph: &Morph| morph.iter().map(|(i, d)| terms.iter().filter(|t| t.0 == *i as usize).map(|t| t.1.dot(*d)).sum::<f32>()).sum::<f32>();
            Rule { size, by_slider: sliders.iter().map(|[low, high]| [effect(low), effect(high)]).collect(), terms }
        };
        Ruler { rules: vec![
            rule(Size::FaceHeight, vec![near(NASION, y), near(CHIN_LOW, -y)]),
            rule(Size::HeadWidth, vec![near(TEMPLE, x)]),
            rule(Size::CheekWidth, vec![near(CHEEK, x)]),
            rule(Size::JawWidth, vec![near(JAW, x)]),
            rule(Size::ChinForward, vec![near(CHIN_FRONT, z), near(SUBNASAL, -z)]),
            rule(Size::NoseHeight, vec![near(NASION, y), near(SUBNASAL, -y)]),
            rule(Size::NoseWidth, vec![near(NOSTRIL, x)]),
            rule(Size::NoseForward, vec![near(NOSE_TIP, z), near(NOSE_SIDE, -z)]),
            rule(Size::EyeLength, vec![near(EYE_OUTER, Vec3::X), near(EYE_INNER, -Vec3::X)]),
            rule(Size::EyeSpacing, vec![near(EYE_INNER, x)]),
            rule(Size::MouthWidth, vec![near(MOUTH_CORNER, x)]),
            rule(Size::EarLength, vec![ends(&ear[ear.len() - 5..], 1.0), ends(&ear[..5], -1.0)]),
            rule(Size::EarUp, vec![ends(&ear, 1.0), near(CHEEK, -y)]),
            rule(Size::MouthOverNose, vec![near(MOUTH_CORNER, x), near(NOSTRIL, -x)]),
        ] }
    }

    /// Размер в миллиметрах у этих точек.
    pub fn measure(&self, size: Size, points: &[Vec3]) -> f32 {
        self.rules.iter().find(|r| r.size == size).map_or(0.0, |r| r.terms.iter().map(|(i, w)| w.dot(points[*i])).sum())
    }

    /// Насколько на самом деле подействует каждый ползунок: от -1 до 1. `base` это лицо без ползунков.
    pub fn effective(&self, p: &Person, base: &[Vec3]) -> [f32; COUNT] {
        let race = p.race();
        let mut v: [f32; COUNT] = std::array::from_fn(|i| if race.has(Slider::ALL[i]) { p.signed(Slider::ALL[i]) } else { 0.0 });
        for _ in 0..3 {
            for (size, spread) in race.spread {
                let rule = self.rules.iter().find(|r| r.size == *size).expect("движок умеет мерить все размеры расы");
                let limit = LIMIT * spread;
                let adds: Vec<f32> = v.iter().zip(&rule.by_slider).map(|(v, [low, high])| if *v < 0.0 { -v * low } else { v * high }).collect();
                let total: f32 = adds.iter().sum();
                let want = if *size == Size::MouthOverNose {
                    // Рот не бывает уже носа. Широкий рот при узком носе бывает.
                    total.max(-self.measure(*size, base).max(0.0))
                } else {
                    soften(total, limit)
                };
                // Ослабляем только тех, кто тянет в ту же сторону и заметно.
                let pulls = |a: &f32| a.signum() == total.signum() && a.abs() > limit * 0.04;
                let strong: f32 = adds.iter().filter(|a| pulls(a)).sum();
                if (total - want).abs() > 0.01 && strong.abs() > 0.01 {
                    let k = ((want - (total - strong)) / strong).clamp(0.0, 1.0);
                    v.iter_mut().zip(&adds).filter(|(_, a)| pulls(a)).for_each(|(v, _)| *v *= k);
                }
            }
        }
        v
    }
}

/// До 60% предела размер растёт свободно, дальше всё медленнее и за предел не выходит.
fn soften(total: f32, limit: f32) -> f32 {
    let part = total.abs() / limit;
    if part <= 0.6 { total } else { total.signum() * limit * (0.6 + 0.4 * ((part - 0.6) / 0.4).tanh()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Model;
    use genofond_core::random::Random;

    /// Самое сильное отклонение среди размеров лица, в долях предела.
    fn worst(model: &Model, p: &Person) -> f32 {
        let v = model.ruler.effective(p, &model.rest);
        p.race().spread.iter().filter(|(size, _)| *size != Size::MouthOverNose).map(|(size, spread)| {
            let rule = model.ruler.rules.iter().find(|r| r.size == *size).unwrap();
            let total: f32 = v.iter().zip(&rule.by_slider).map(|(v, [low, high])| if *v < 0.0 { -v * low } else { v * high }).sum();
            total.abs() / (LIMIT * spread)
        }).fold(0.0, f32::max)
    }

    #[test]
    fn no_set_of_sliders_leaves_human_anatomy() {
        let model = Model::load();
        let mut random = Random::new(4);
        for i in 0..200 {
            let mut p = random.person();
            // Половина людей с выкрученными до упора ползунками.
            if i % 2 == 0 {
                for s in Slider::ALL {
                    p.set(s, if random.next() % 2 == 0 { 0.0 } else { 100.0 });
                }
            }
            let share = worst(&model, &p);
            assert!(share < 1.08, "размер ушёл за предел: {share:.2}");
        }
    }

    #[test]
    fn ordinary_faces_are_not_touched_and_humans_have_no_pointed_ears() {
        let model = Model::load();
        let mut p = Person::default();
        p.set(Slider::NoseWidth, 65.0);
        p.set(Slider::EyeSize, 40.0);
        p.set(Slider::EarPointed, 100.0);
        let v = model.ruler.effective(&p, &model.rest);
        assert!((v[Slider::NoseWidth as usize] - 0.3).abs() < 1e-3);
        assert!((v[Slider::EyeSize as usize] + 0.2).abs() < 1e-3);
        assert_eq!(v[Slider::EarPointed as usize], 0.0);
    }
}
