//! Ресницы: у мужчин и у женщин свой набор видов. Ползунок один и тот же ген, поэтому сын
//! длинноресной матери получит самые пышные из мужских, а не женские. Руками можно выбрать любой набор.
//! Сами рисунки: данные/ресницы.png, в нём виды стоят в том же порядке.

use crate::aging::Aging;
use crate::marks;
use crate::person::{Person, Sex};
use crate::sliders::Slider;

pub const KINDS: usize = 8;
pub const MEN: [&str; KINDS] = ["Почти не видны", "Редкие", "Короткие", "Обычные", "Прямые", "Густые", "Длинные", "Густые длинные"];
pub const WOMEN: [&str; KINDS] = ["Скромные", "Обычные", "Длинные", "Густые", "Кошачьи", "Распахнутые", "Пушистые", "Кукольные"];
pub const SETS: [&str; 3] = ["Мужские", "По полу", "Женские"];

/// Из какого набора ресницы: 0 мужской, 1 женский.
pub fn set(p: &Person) -> usize {
    match marks::kind(p.get(Slider::LashSet), SETS.len()) {
        0 => 0,
        2 => 1,
        _ => (p.sex == Sex::Female) as usize,
    }
}

/// Выбранный вид и тот, что виден сейчас: с возрастом ресницы редеют, у малышей они ещё короткие.
pub fn chosen(p: &Person) -> usize {
    marks::kind(p.get(Slider::Lashes), KINDS)
}

pub fn shown(p: &Person) -> usize {
    let aging = Aging::of(p);
    let less = (1.0 - p.age / 10.0).max(0.0) * 2.0 + 0.8 * aging.droop.min(1.0) + 2.6 * aging.bone;
    (chosen(p) as f32 - less).round().max(0.0) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sexes_have_their_own_lashes_but_any_can_be_chosen_by_hand() {
        let of = |sex| Person { sex, ..Default::default() };
        assert_eq!((set(&of(Sex::Male)), set(&of(Sex::Female))), (0, 1));
        let mut p = of(Sex::Male);
        p.set(Slider::LashSet, marks::value(2, SETS.len()));
        assert_eq!(set(&p), 1);
        p.set(Slider::Lashes, 100.0);
        p.age = 25.0;
        assert_eq!((chosen(&p), shown(&p)), (KINDS - 1, KINDS - 1));
        p.age = 95.0;
        assert!(shown(&p) < KINDS - 2, "у старых ресницы реже");
    }
}
