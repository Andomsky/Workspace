//! Рост: что видно у ребёнка из того, что в нём заложено. Гены одни на всю жизнь, но кости лица
//! вырастают годами, волосы и борода появляются не сразу. Глаза, губы, щёки, уши и брови у детей
//! различаются так же, как у взрослых, поэтому их не ослабляем: иначе все дети на одно лицо.

use crate::person::{Person, Sex};
use crate::sliders::Slider;

/// До этого возраста у младенца только пушок, с этого своя причёска.
pub const FUZZ: f32 = 2.0;
pub const OWN_HAIR: f32 = 4.0;
/// С этого возраста у юношей пробивается щетина, а с этого растёт борода.
pub const FIRST_STUBBLE: f32 = 15.0;
pub const BEARD: f32 = 18.0;

fn along(table: &[(f32, f32)], age: f32) -> f32 {
    let next = table.iter().position(|a| a.0 >= age).unwrap_or(table.len() - 1).max(1);
    let (a, b) = (table[next - 1], table[next]);
    a.1 + (b.1 - a.1) * ((age - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)
}

/// Какая доля черты лица видна в этом возрасте.
pub fn strength(s: Slider, age: f32) -> f32 {
    use Slider::*;
    match s {
        // Кости и хрящи, которые дорастают к концу взросления: переносица, челюсть, подбородок, надбровье.
        NoseLength | NoseBridge | NoseGreek | NoseForward | NoseDepth | NoseHeight | ChinForward | ChinHeight | ChinCleft | JawWidth | JawDrop
        | BrowRidge | Cheekbones | Prognathism | FaceLength | ForeheadSlope | LaughLines | Philtrum => along(&[(1.0, 0.58), (6.0, 0.70), (12.0, 0.86), (18.0, 1.0)], age),
        // Мягкие черты у детей даже заметнее: щёки, форма головы, глаза и уши на маленьком лице крупнее.
        CheekVolume | CheekInner | CheekHeight | FaceOval | HeadWidth | HeadDepth | EyeSize | EyeSpacing | EyeTilt | EarOut | EarSize | Epicanthus =>
            along(&[(1.0, 1.45), (6.0, 1.30), (12.0, 1.12), (18.0, 1.0)], age),
        _ => along(&[(1.0, 1.10), (6.0, 1.05), (18.0, 1.0)], age),
    }
}

/// Причёска, которая видна в этом возрасте. У младенцев волос нет, у маленьких они ещё короткие.
pub fn hairstyle(p: &Person) -> &str {
    match p.age {
        age if age < FUZZ => "bald",
        age if age < OWN_HAIR && !["bald", "buzz"].contains(&p.hairstyle.as_str()) => if p.get(Slider::HairCurl) > 62.0 { "buzz" } else { "crop" },
        _ => &p.hairstyle,
    }
}

/// Насколько закрашена кожа головы: у новорождённого её видно, к двум годам появляется пушок.
pub fn scalp(p: &Person) -> f32 {
    if p.hairstyle == "bald" { 0.0 } else { along(&[(1.0, 0.0), (FUZZ, 0.45), (OWN_HAIR, 0.85), (8.0, 1.0)], p.age) }
}

/// Борода, которая видна в этом возрасте.
pub fn beard(p: &Person) -> &str {
    match p.age {
        _ if p.sex == Sex::Female && p.beard == "none" => "none",
        age if age < FIRST_STUBBLE => "none",
        age if age < BEARD && p.beard != "none" => "stubble",
        _ => &p.beard,
    }
}

/// Насколько выросла борода: у юношей она редкая, полной силы достигает к 25 годам.
pub fn beard_strength(age: f32) -> f32 {
    along(&[(FIRST_STUBBLE, 0.25), (BEARD, 0.55), (25.0, 1.0)], age)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(age: f32) -> Person {
        Person { sex: Sex::Male, age, hairstyle: "long".into(), beard: "full".into(), ..Default::default() }
    }

    #[test]
    fn babies_have_neither_hair_nor_beard() {
        assert_eq!((hairstyle(&person(1.0)), beard(&person(1.0))), ("bald", "none"));
        assert_eq!((hairstyle(&person(3.0)), beard(&person(12.0))), ("crop", "none"));
        assert_eq!((hairstyle(&person(5.0)), beard(&person(16.0)), beard(&person(30.0))), ("long", "stubble", "full"));
        assert!(scalp(&person(1.0)) == 0.0 && scalp(&person(30.0)) == 1.0);
    }

    #[test]
    fn a_child_keeps_its_own_eyes_and_lips_but_not_the_big_nose() {
        assert!(strength(Slider::EyeTilt, 3.0) > 1.0 && strength(Slider::LipFullness, 3.0) > 0.9);
        assert!(strength(Slider::NoseBridge, 3.0) < 0.7);
        for s in Slider::ALL {
            assert_eq!(strength(s, 30.0), 1.0, "{}", s.info().name);
        }
    }
}
