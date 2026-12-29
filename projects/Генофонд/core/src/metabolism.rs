//! Обмен веществ и вес. Сам вес детям не передаётся, передаётся то, как легко он набирается.
//!
//! Эктоморф, мезоморф и эндоморф описывают фигуру, а не обмен веществ: это три шкалы Хита и Картера
//! (жир, мышцы, тонкость). В игре за именем типа стоят два ползунка, набор жира и набор мышц,
//! и тип человека это ближайшее имя. Склонность к ожирению отдельно: это болезнь, а не телосложение.
//!
//! Толстым становится тот, кому хватает еды. В средневековье её хватало немногим, поэтому наклонность к полноте у
//! большинства не видна (`Table`). Ориентир: у ветеранов США конца XIX века средний индекс массы тела 23, ожирение у
//! 3,4%, у кадетов Вест-Пойнта средний 20,5–21 (KNOWLEDGE.md). Позже вес начнут менять и другие условия жизни: образ
//! жизни, сон, стресс, гормональный фон.

use crate::person::{Person, Sex};
use crate::random::Random;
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

/// Сколько еды на столе: 0 впроголодь, 1 ешь сколько хочешь.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Table(pub f32);

impl Table {
    pub const PLENTY: Table = Table(1.0);

    /// Стол случайного жителя: у большинства скудный, у немногих сытый, богатых единицы.
    pub fn of_settler(random: &mut Random) -> Table {
        Table(match random.range(0.0, 1.0) {
            luck if luck < 0.03 => random.range(0.7, 1.0),
            luck if luck < 0.13 => random.range(0.35, 0.7),
            _ => random.range(0.05, 0.30),
        })
    }
}

/// Вес и мускулы, которые сложатся сами при такой еде. Обе величины на шкале от 0 до 100.
pub fn usual(p: &Person, table: Table) -> (f32, f32) {
    // С годами вес понемногу прибывает, после семидесяти тает вместе с мышцами.
    let years = (p.age.clamp(20.0, 55.0) - 20.0) * 0.16 - (p.age - 70.0).max(0.0) * 0.40;
    let grown = ((p.age - 3.0) / 15.0).clamp(0.2, 1.0);
    let pull = ((p.get(Slider::FatGain) - 50.0) * 0.65 + p.get(Slider::ObesityRisk) * 0.34) * grown + years;
    // Поправиться при скудном столе не на чем, поэтому и середина ниже. У женщин на той же ступени вес меньше.
    let middle = if p.sex == Sex::Male { 39.0 } else { 46.0 };
    let weight = middle + 6.0 * table.0 + if pull > 0.0 { pull * (0.10 + 0.90 * table.0) } else { pull * 0.60 };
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
        let of = |fat, muscle, risk| usual(&person(fat, muscle, risk), Table::PLENTY);
        let (thin, stout, ill) = (of(16.0, 24.0, 0.0), of(86.0, 56.0, 0.0), of(86.0, 56.0, 90.0));
        assert!(thin.0 < 42.0 && stout.0 > 65.0 && ill.0 > stout.0 + 20.0, "{thin:?} {stout:?} {ill:?}");
        assert!(of(44.0, 88.0, 0.0).1 > thin.1 + 35.0);
        // Впроголодь не растолстеет и больной.
        assert!(usual(&person(86.0, 56.0, 90.0), Table(0.1)).0 < 65.0);
    }
}
