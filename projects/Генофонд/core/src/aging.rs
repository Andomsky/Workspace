//! Как человек стареет. В основе пять типов старения лица по И. И. Кольгуненко:
//! усталый, мелкоморщинистый, деформационный, мускульный и комбинированный.
//! Тип не выбирают: он складывается из телосложения, кожи и происхождения, а гены его сдвигают.
//! Все изменения растут плавно и к ста годам доходят до полной силы.

use crate::person::{MAX_AGE, Person};
use crate::sliders::Slider;

/// Насколько сильны разные признаки старости. 0: признака нет, 1: выражен.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Aging {
    /// Обвисание: брыли, второй подбородок, потеря овала, грудь и живот.
    pub sag: f32,
    /// Усталость: мешки под глазами, опущенные уголки глаз и рта, носогубные складки.
    pub droop: f32,
    /// Крупные морщины: лоб, складки у носа.
    pub coarse: f32,
    /// Сетка мелких морщин.
    pub fine: f32,
    /// Ткани усыхают, кожа прилегает к черепу.
    pub shrink: f32,
    /// Меняется сам череп: глазницы шире, верхняя челюсть отступает. Есть у всех.
    pub bone: f32,
    /// Пигментные пятна.
    pub spots: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Tired,
    FineWrinkled,
    Deformational,
    Muscular,
    Combined,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Tired => "усталый",
            Kind::FineWrinkled => "мелкоморщинистый",
            Kind::Deformational => "деформационный",
            Kind::Muscular => "мускульный",
            Kind::Combined => "комбинированный",
        }
    }
}

/// Склонности человека: насколько каждый признак сильнее обычного.
struct Leaning {
    sag: f32,
    droop: f32,
    fine: f32,
    shrink: f32,
    /// На сколько лет позже начинается старение.
    later: f32,
    /// Мускульный тип долго выглядит молодо, потом сдаёт быстро.
    sudden: f32,
}

fn ramp(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Ген-склонность: 50 ничего не меняет, 0 ослабляет в два с половиной раза, 100 усиливает в 1,6.
fn gene(p: &Person, slider: Slider) -> f32 {
    let v = p.signed(slider);
    1.0 + 0.6 * v
}

fn leaning(p: &Person) -> Leaning {
    // Полные стареют по деформационному типу, худые по мелкоморщинистому.
    let (full, slim) = (ramp(52.0, 90.0, p.weight), ramp(48.0, 12.0, p.weight));
    // Мускульный тип чаще всего у людей восточноазиатской внешности, полнота его перебивает.
    let muscular = p.ancestry[1] * (1.0 - 0.7 * full);
    // Светлая кожа сильнее страдает от солнца.
    let light = ramp(45.0, 90.0, p.get(Slider::SkinTone));
    Leaning {
        sag: (0.80 + 0.70 * full - 0.35 * slim - 0.45 * muscular) * gene(p, Slider::AgeSag),
        droop: (1.05 - 0.15 * full - 0.10 * slim - 0.35 * muscular) * gene(p, Slider::AgeDroop),
        fine: (0.70 + 0.65 * slim - 0.35 * full + 0.20 * light - 0.35 * muscular) * gene(p, Slider::AgeWrinkle),
        shrink: (0.35 + 0.65 * slim - 0.30 * full + 0.10 * muscular) * gene(p, Slider::AgeWrinkle),
        later: 7.0 * muscular - 4.0 * slim - 11.0 * p.signed(Slider::SkinAging),
        sudden: 0.5 * muscular,
    }
}

impl Aging {
    pub fn of(p: &Person) -> Aging {
        let l = leaning(p);
        // Плавно от начала до ста лет; `curve` больше 1: сначала медленно, потом быстрее.
        let grow = |start: f32, curve: f32| {
            let start = start + l.later;
            ((p.age - start) / (MAX_AGE - start)).clamp(0.0, 1.0).powf(curve + l.sudden)
        };
        Aging {
            sag: 1.75 * grow(42.0, 1.4) * l.sag,
            droop: 1.50 * grow(38.0, 1.3) * l.droop,
            coarse: 1.70 * grow(30.0, 1.5) * (0.6 + 0.4 * l.droop),
            fine: 1.25 * grow(40.0, 1.5) * l.fine,
            shrink: grow(55.0, 1.6) * l.shrink,
            bone: grow(50.0, 1.6),
            spots: grow(48.0, 1.3) * (0.8 + 0.3 * p.ancestry[1]),
        }
    }

    /// Тип старения этого человека.
    pub fn kind(p: &Person) -> Kind {
        let l = leaning(p);
        if l.sag < 0.62 && l.fine < 0.70 && l.droop < 0.85 {
            return Kind::Muscular;
        }
        let mut score = [(l.droop, Kind::Tired), (l.fine, Kind::FineWrinkled), (l.sag * 0.95, Kind::Deformational)];
        score.sort_by(|a, b| b.0.total_cmp(&a.0));
        if score[0].0 < score[1].0 * 1.07 { Kind::Combined } else { score[0].1 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(age: f32, weight: f32, asian: f32) -> Person {
        Person { age, weight, ancestry: [0.0, asian, 1.0 - asian], ..Default::default() }
    }

    #[test]
    fn kind_follows_body_and_origin() {
        assert_eq!(Aging::kind(&person(70.0, 50.0, 0.0)), Kind::Tired);
        assert_eq!(Aging::kind(&person(70.0, 95.0, 0.0)), Kind::Deformational);
        assert_eq!(Aging::kind(&person(70.0, 8.0, 0.0)), Kind::FineWrinkled);
        assert_eq!(Aging::kind(&person(70.0, 50.0, 1.0)), Kind::Muscular);
        let mut p = person(70.0, 50.0, 0.0);
        p.set(Slider::AgeWrinkle, 100.0);
        p.set(Slider::AgeDroop, 30.0);
        assert_eq!(Aging::kind(&p), Kind::FineWrinkled, "ген сильнее телосложения");
    }

    #[test]
    fn everything_sags_and_wrinkles_at_least_a_little() {
        for weight in [5.0, 50.0, 95.0] {
            let a = Aging::of(&person(90.0, weight, 0.0));
            assert!(a.sag > 0.25 && a.fine > 0.25 && a.droop > 0.25, "{a:?}");
        }
    }

    #[test]
    fn aging_is_gradual() {
        for (weight, asian) in [(10.0, 0.0), (50.0, 0.0), (95.0, 0.0), (50.0, 1.0)] {
            let at = |age: i32| {
                let a = Aging::of(&person(age as f32, weight, asian));
                [a.sag, a.droop, a.coarse, a.fine, a.shrink, a.bone, a.spots]
            };
            assert_eq!(at(22), [0.0; 7]);
            for age in 23..=100 {
                for (now, before) in at(age).iter().zip(at(age - 1)) {
                    assert!((0.0..0.09).contains(&(now - before)), "скачок {} в {age} лет", now - before);
                }
            }
        }
    }

    #[test]
    fn muscular_type_looks_young_longer() {
        let (a, b) = (Aging::of(&person(55.0, 50.0, 1.0)), Aging::of(&person(55.0, 50.0, 0.0)));
        assert!(a.sag < b.sag * 0.5 && a.fine < b.fine * 0.5);
    }
}
