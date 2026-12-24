//! Обмен веществ и вес. Сам вес детям не передаётся, передаётся то, как легко он набирается.
//!
//! Эктоморф, мезоморф и эндоморф описывают фигуру, а не обмен веществ: это три шкалы Хита и Картера
//! (жир, мышцы, тонкость). В игре за именем типа стоят два ползунка, набор жира и набор мышц,
//! и тип человека это ближайшее имя. Склонность к ожирению отдельно: это болезнь, а не телосложение.
//!
//! Позже вес начнут менять и условия жизни: еда, образ жизни, сон, стресс, гормональный фон.

use crate::person::{Person, Sex};
use crate::sliders::Slider;

/// Имя типа, набор жира, набор мышц.
pub const TYPES: [(&str, f32, f32); 3] = [("Эктоморф", 16.0, 24.0), ("Мезоморф", 44.0, 88.0), ("Эндоморф", 86.0, 56.0)];

/// Ближайший тип. Возле середины все смешаны, как и большинство людей.
pub fn kind(p: &Person) -> &'static str {
    let (fat, muscle) = (p.get(Slider::FatGain), p.get(Slider::MuscleGain));
    let far = |t: &(&str, f32, f32)| (t.1 - fat).hypot(t.2 - muscle);
    let best = TYPES.iter().min_by(|a, b| far(a).total_cmp(&far(b))).expect("типы есть");
    if far(best) < 27.0 { best.0 } else { "Смешанный" }
}

/// Вес и мускулы, которые сложатся сами при обычной жизни. Обе величины на шкале от 0 до 100.
pub fn usual(p: &Person) -> (f32, f32) {
    // С годами вес понемногу прибывает, после семидесяти тает вместе с мышцами.
    let years = (p.age.clamp(20.0, 55.0) - 20.0) * 0.16 - (p.age - 70.0).max(0.0) * 0.40;
    let grown = ((p.age - 3.0) / 15.0).clamp(0.2, 1.0);
    let weight = 48.0 + ((p.get(Slider::FatGain) - 50.0) * 0.65 + p.get(Slider::ObesityRisk) * 0.34) * grown + years;
    let sex = if p.sex == Sex::Male { 1.0 } else { 0.9 };
    let muscle = 50.0 + (p.get(Slider::MuscleGain) - 50.0) * 0.75 * grown * sex - (p.age - 45.0).max(0.0) * 0.38;
    (weight.clamp(2.0, 100.0).round(), muscle.clamp(2.0, 100.0).round())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(fat: f32, muscle: f32, risk: f32) -> Person {
        let mut p = Person::default();
        [(Slider::FatGain, fat), (Slider::MuscleGain, muscle), (Slider::ObesityRisk, risk)].iter().for_each(|(s, v)| p.set(*s, *v));
        p
    }

    #[test]
    fn types_are_names_for_places_on_two_sliders() {
        for (name, fat, muscle) in TYPES {
            assert_eq!(kind(&person(fat, muscle, 0.0)), name);
        }
        assert_eq!(kind(&person(50.0, 50.0, 0.0)), "Смешанный");
    }

    #[test]
    fn metabolism_and_the_disease_both_raise_weight() {
        let (thin, stout, ill) = (usual(&person(16.0, 24.0, 0.0)), usual(&person(86.0, 56.0, 0.0)), usual(&person(86.0, 56.0, 90.0)));
        assert!(thin.0 < 32.0 && stout.0 > 65.0 && ill.0 > stout.0 + 20.0, "{thin:?} {stout:?} {ill:?}");
        assert!(usual(&person(44.0, 88.0, 0.0)).1 > thin.1 + 35.0);
    }
}
