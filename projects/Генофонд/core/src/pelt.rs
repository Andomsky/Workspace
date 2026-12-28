//! Волосы на теле: где растут и насколько густы. Рисунок и густота наследуются, а сколько их видно,
//! зависит от пола и возраста: появляются с взрослением, на груди позже, чем на руках, на спине
//! последними. У женщин только лёгкие на предплечьях и голенях.

use crate::marks;
use crate::person::{Person, Sex};
use crate::random::Random;
use crate::sliders::Slider;

pub const KINDS: [&str; 6] = ["Почти гладкое", "Руки и ноги", "Дорожка до пупка", "На груди", "Грудь и живот", "Везде"];

/// Насколько густо на каждом месте у самого волосатого мужчины с таким рисунком.
const PATTERNS: [Pelt; 6] = [
    Pelt { chest: 0.0, trail: 0.12, belly: 0.0, back: 0.0, arms: 0.30, legs: 0.42 },
    Pelt { chest: 0.06, trail: 0.25, belly: 0.0, back: 0.0, arms: 0.90, legs: 1.00 },
    Pelt { chest: 0.18, trail: 1.00, belly: 0.10, back: 0.0, arms: 0.62, legs: 0.80 },
    Pelt { chest: 1.00, trail: 0.50, belly: 0.10, back: 0.0, arms: 0.72, legs: 0.82 },
    Pelt { chest: 0.95, trail: 1.00, belly: 0.75, back: 0.10, arms: 0.90, legs: 1.00 },
    Pelt { chest: 1.00, trail: 1.00, belly: 0.90, back: 0.80, arms: 1.00, legs: 1.00 },
];
/// Как часто встречается рисунок и сколько волос на теле у негроидов, монголоидов и европеоидов.
/// Источника с прямым сравнением не нашёл, числа на глаз: у восточных азиатов заметно меньше.
const OFTEN: [[f32; 3]; 6] = [[2.0, 4.0, 1.0], [3.0, 3.0, 2.0], [1.5, 1.5, 2.0], [2.0, 0.4, 3.0], [1.0, 0.15, 2.4], [0.3, 0.03, 0.9]];
const AMOUNT: [(f32, f32); 3] = [(30.0, 14.0), (15.0, 9.0), (52.0, 20.0)];

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Pelt {
    pub chest: f32,
    /// «Тёщина бородка»: полоска снизу до пупка, не выше.
    pub trail: f32,
    pub belly: f32,
    pub back: f32,
    pub arms: f32,
    pub legs: f32,
}

fn grown(from: f32, to: f32, age: f32) -> f32 {
    let t = ((age - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Pelt {
    pub fn of(p: &Person) -> Pelt {
        let amount = p.get(Slider::BodyHair) / 100.0;
        let most = PATTERNS[marks::kind(p.get(Slider::BodyHairKind), KINDS.len())];
        // На голенях у стариков волосы редеют.
        let (limbs, old) = (grown(12.0, 19.0, p.age), 1.0 - 0.45 * grown(60.0, 90.0, p.age));
        if p.sex == Sex::Female {
            return Pelt { arms: 0.13 * amount * most.arms * limbs, legs: 0.15 * amount * most.legs * limbs * old, ..Pelt::default() };
        }
        let chest = amount * grown(15.0, 28.0, p.age);
        Pelt {
            chest: most.chest * chest,
            trail: most.trail * amount * grown(14.0, 21.0, p.age),
            belly: most.belly * chest,
            back: most.back * amount * grown(22.0, 48.0, p.age),
            arms: most.arms * amount * limbs,
            legs: most.legs * amount * limbs * old,
        }
    }
}

/// Волосы на теле стартового жителя: рисунок и густота по народу.
pub fn settle(p: &mut Person, random: &mut Random) {
    let mix = |of: [f32; 3]| of.iter().zip(p.ancestry).map(|(v, a)| v * a).sum::<f32>();
    let often = OFTEN.map(mix);
    let (mean, spread) = (mix(AMOUNT.map(|a| a.0)), mix(AMOUNT.map(|a| a.1)));
    let mut dice = random.range(0.0, often.iter().sum());
    let kind = often.iter().position(|o| { dice -= o; dice <= 0.0 }).unwrap_or(0);
    p.set(Slider::BodyHairKind, marks::value(kind, KINDS.len()));
    p.set(Slider::BodyHair, random.bell(mean, spread).round());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(sex: Sex, age: f32, kind: usize) -> Person {
        let mut p = Person { sex, age, ..Default::default() };
        p.set(Slider::BodyHair, 100.0);
        p.set(Slider::BodyHairKind, marks::value(kind, KINDS.len()));
        p
    }

    #[test]
    fn hair_comes_with_age_first_on_the_limbs_then_on_the_chest_and_back() {
        for kind in 0..KINDS.len() {
            assert_eq!(Pelt::of(&person(Sex::Male, 10.0, kind)), Pelt::default(), "у детей волос на теле нет");
        }
        let at = |age| Pelt::of(&person(Sex::Male, age, 5));
        assert!(at(17.0).arms > at(17.0).chest && at(17.0).back == 0.0);
        assert!(at(30.0).chest > 0.9 && at(50.0).back > at(30.0).back);
        assert!(at(85.0).legs < at(50.0).legs, "к старости на голенях редеют");
    }

    #[test]
    fn women_have_only_a_little_on_arms_and_shins() {
        for kind in 0..KINDS.len() {
            let h = Pelt::of(&person(Sex::Female, 40.0, kind));
            assert!(h.chest + h.trail + h.belly + h.back == 0.0 && h.arms <= 0.20 && h.legs <= 0.24);
        }
    }
}
