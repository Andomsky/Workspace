//! Косоглазие: один глаз смотрит прямо, другой отклонён. Числа и источники: KNOWLEDGE.md, «Альбинизм и косоглазие».

use crate::albinism;
use crate::marks;
use crate::person::Person;
use crate::random::Random;
use crate::sliders::Slider;

pub const KINDS: [&str; 4] = ["Внутрь", "Наружу", "Вверх", "Вниз"];
pub const EYES: [&str; 2] = ["Правый глаз", "Левый глаз"];

/// У 1,9% людей. Глаз смотрит наружу у 1,2%, внутрь у 0,8%, но у европеоидов чаще внутрь.
const CHANCE: f32 = 0.019;
const USUAL: [[f32; 4]; 3] = [[0.30, 0.64, 0.04, 0.02], [0.28, 0.66, 0.04, 0.02], [0.56, 0.38, 0.04, 0.02]];
/// Самое сильное отклонение, в градусах.
const MOST: f32 = 32.0;

/// На сколько радиан отклонены правый и левый глаз: влево от человека и вверх.
pub fn angles(p: &Person) -> [[f32; 2]; 2] {
    let turn = (p.get(Slider::Squint) / 100.0 * MOST).to_radians();
    let left = marks::kind(p.get(Slider::SquintEye), EYES.len()) == 1;
    // Внутрь это к носу: левый глаз поворачивается вправо, правый влево.
    let inward = if left { -turn } else { turn };
    let moved = match marks::kind(p.get(Slider::SquintKind), KINDS.len()) {
        0 => [inward, 0.0],
        1 => [-inward, 0.0],
        2 => [0.0, 0.7 * turn],
        _ => [0.0, -0.7 * turn],
    };
    if left { [[0.0; 2], moved] } else { [moved, [0.0; 2]] }
}

/// Косит ли стартовый житель. Альбиносы косят чаще.
pub fn settle(p: &mut Person, random: &mut Random) {
    let chance = if albinism::amount(p) > 0.0 { albinism::SQUINT } else { CHANCE };
    let sick = random.range(0.0, 1.0) < chance;
    p.set(Slider::Squint, if sick { random.range(24.0, 85.0).round() } else { 0.0 });
    let weights: [f32; 4] = std::array::from_fn(|k| USUAL.iter().zip(p.ancestry).map(|(u, a)| u[k] * a).sum());
    let mut dice = random.range(0.0, weights.iter().sum());
    let k = weights.iter().position(|w| { dice -= w; dice <= 0.0 }).unwrap_or(0);
    p.set(Slider::SquintKind, marks::value(k, KINDS.len()));
    p.set(Slider::SquintEye, marks::value((random.next() % 2) as usize, EYES.len()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_eye_turns_and_it_turns_where_asked() {
        let mut p = Person::default();
        assert_eq!(angles(&p), [[0.0; 2]; 2], "сам по себе никто не косит");
        p.set(Slider::Squint, 60.0);
        for eye in 0..2 {
            p.set(Slider::SquintEye, marks::value(eye, 2));
            let to_nose = if eye == 1 { -1.0 } else { 1.0 };
            let at = |p: &mut Person, k: usize| { p.set(Slider::SquintKind, marks::value(k, 4)); angles(p) };
            assert!(at(&mut p, 0)[eye][0] * to_nose > 0.2 && at(&mut p, 1)[eye][0] * to_nose < -0.2, "внутрь и наружу");
            assert!(at(&mut p, 2)[eye][1] > 0.1 && at(&mut p, 3)[eye][1] < -0.1, "вверх и вниз");
            assert_eq!(angles(&p)[1 - eye], [0.0; 2], "второй глаз смотрит прямо");
        }
    }

    #[test]
    fn about_two_people_in_a_hundred_squint() {
        let mut random = Random::new(4);
        let mut p = Person::default();
        let count = (0..40_000).filter(|_| { settle(&mut p, &mut random); p.get(Slider::Squint) > 0.0 }).count();
        assert!((0.015..0.023).contains(&(count as f32 / 40_000.0)), "{count}");
    }
}
