//! Осанка в старости. Горбятся не все: сильно согнутая спина бывает у 20–40% пожилых, и чуть больше
//! половины различий между людьми передаётся по наследству. Спина начинает гнуться после сорока,
//! у женщин быстрее. Источники в KNOWLEDGE.md.
//!
//! Остальное это жизнь: здоровье, переломы, работа, питание. Пока она у всех обычная (`LIFE`), а от
//! неё уже зависят мускулы: сильная спина держится прямо.

use crate::person::{Person, Sex};
use crate::sliders::Slider;

/// Насколько жизнь согнула спину: 1 обычная. Позже это число посчитают здоровье и образ жизни.
const LIFE: f32 = 1.0;
/// С какого возраста спина гнётся и во сколько лет доходит до предела.
const START: f32 = 45.0;
const END: f32 = 100.0;

/// Сутулость: 0 прямая спина, 1 согнутая, 2 скрюченная.
pub fn stoop(p: &Person) -> f32 {
    let gene = p.get(Slider::Stoop) / 100.0;
    let years = ((p.age - START) / (END - START)).clamp(0.0, 1.0).powf(1.5);
    let sex = if p.sex == Sex::Female { 1.20 } else { 1.0 };
    let weak = 1.0 - 0.25 * (p.muscle - 50.0) / 50.0;
    // У большинства спина и в старости почти прямая, у немногих сгибается пополам.
    let old = years * (0.10 + 2.0 * gene.powf(2.4)) * sex * weak * LIFE;
    // Самые склонные сутулятся с молодости, но едва заметно.
    let young = 0.14 * ((gene - 0.60) / 0.40).max(0.0) * ((p.age - 8.0) / 10.0).clamp(0.0, 1.0);
    (old + young).min(2.0)
}

/// С такой сутулости спина заметно согнута.
pub const HUNCHED: f32 = 0.40;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::random::Random;

    #[test]
    fn some_stay_straight_and_some_bend_double() {
        let person = |sex, age, gene| { let mut p = Person { sex, age, ..Default::default() }; p.set(Slider::Stoop, gene); stoop(&p) };
        assert!(person(Sex::Male, 90.0, 10.0) < 0.15 && person(Sex::Female, 100.0, 100.0) > 1.8);
        assert!(person(Sex::Male, 25.0, 50.0) == 0.0 && person(Sex::Male, 25.0, 100.0) < 0.2);
        for gene in [0.0, 50.0, 100.0] {
            assert!((40..100).all(|a| person(Sex::Male, a as f32 + 1.0, gene) >= person(Sex::Male, a as f32, gene)), "спина не разгибается");
        }
    }

    /// Сильно согнута спина у 20–40% пожилых, у женщин чаще.
    #[test]
    fn as_many_old_people_stoop_as_in_life() {
        let mut random = Random::new(17);
        let old: Vec<Person> = (0..6000).map(|_| { let mut p = random.person(); p.age = 65.0 + random.range(0.0, 25.0); p }).collect();
        let share = |sex| { let of: Vec<_> = old.iter().filter(|p| p.sex == sex).collect(); of.iter().filter(|p| stoop(p) > HUNCHED).count() as f32 / of.len() as f32 };
        let (men, women) = (share(Sex::Male), share(Sex::Female));
        assert!(men > 0.18 && women < 0.42 && women > men, "сутулых мужчин {men:.2}, женщин {women:.2}");
    }
}
