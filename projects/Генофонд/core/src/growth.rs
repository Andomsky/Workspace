//! Рост: что видно у ребёнка из того, что в нём заложено. Гены одни на всю жизнь, но кости лица
//! вырастают годами, волосы и борода появляются не сразу. Глаза, губы, щёки, уши и брови у детей
//! различаются так же, как у взрослых, поэтому их не ослабляем: иначе все дети на одно лицо.

use crate::barber::{self, ChildHair};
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
        NoseBridge | NoseGreek | NoseForward | NoseDepth | ChinForward | ChinCleft | JawDrop | BrowRidge | Prognathism | LaughLines | Philtrum =>
            along(&[(1.0, 0.58), (6.0, 0.70), (12.0, 0.86), (18.0, 1.0)], age),
        // Склад лица виден с рождения, только сами кости пока мельче.
        NoseLength | NoseHeight | ChinHeight | JawWidth | Cheekbones | FaceLength | ForeheadSlope => along(&[(1.0, 0.95), (6.0, 0.95), (18.0, 1.0)], age),
        // Наклон глаз у человека один на всю жизнь. Глазная щель у малышей уже, поэтому тот же угол это
        // сдвиг поменьше: доля её взрослой ширины в модели (печатает инструменты/модель/build.py).
        EyeTilt | EyeInnerCorner | EyeOuterCorner | EyeHeight => along(&[(1.0, 0.77), (3.0, 0.81), (6.0, 0.845), (12.0, 0.90), (14.0, 0.935), (18.0, 0.98), (25.0, 1.0)], age),
        // Мягкие черты у детей даже заметнее: щёки, форма головы, глаза и уши на маленьком лице крупнее.
        CheekVolume | CheekInner | CheekHeight | FaceOval | HeadWidth | HeadDepth | EyeSize | EyeSpacing | EarOut | EarSize =>
            along(&[(1.0, 1.70), (6.0, 1.40), (12.0, 1.14), (18.0, 1.0)], age),
        // Веки и их складка у ребёнка те же, что у взрослого.
        Epicanthus | EyeOpen | EyeInnerOpen | EyeOuterOpen | LidAngle | Eyelid | AsymEyes | AsymEyeSize => 1.0,
        _ => along(&[(1.0, 1.38), (6.0, 1.20), (18.0, 1.0)], age),
    }
}

/// Причёска, которая видна в этом возрасте. У младенцев пушок, у маленьких волосы ещё короткие,
/// а взрослые причёски детям делают, только если это разрешено правилами.
pub fn hairstyle<'a>(p: &'a Person, rules: &ChildHair) -> &'a str {
    let chosen = rules.shown(p);
    match p.age {
        age if age < FUZZ => "bald",
        age if age < OWN_HAIR && !["bald", "buzz"].contains(&chosen) => if p.get(Slider::HairCurl) > 62.0 { "buzz" } else { "crop" },
        _ => chosen,
    }
}

/// Насколько густы волосы на голове: у малышей это светлый пушок.
pub fn scalp(age: f32) -> f32 {
    along(&[(1.0, 0.42), (FUZZ, 0.60), (OWN_HAIR, 0.90), (8.0, 1.0)], age)
}

/// Насколько проступила щетина через столько дней после бритья: через три дня заметна, через две
/// недели почти сплошная.
pub fn stubble(days: f32) -> f32 {
    1.0 - (-days.max(0.0) / 6.0).exp()
}

/// Щетина на щеках и подбородке этого человека. У женщин и детей её нет.
pub fn face_stubble(p: &Person) -> f32 {
    if p.sex == Sex::Female { 0.0 } else { stubble(p.unshaven) * beard_strength(p.age) }
}

/// Борода, которая видна в этом возрасте.
pub fn beard(p: &Person) -> &str {
    match p.age {
        _ if p.sex == Sex::Female => "none",
        age if age < FIRST_STUBBLE => "none",
        age if age < BEARD && (p.beard != "none" || p.moustache != "none") => "stubble",
        _ => &p.beard,
    }
}

/// С этого возраста брови могут быть подправлены.
pub const TRIMMED: f32 = 15.0;

/// Подправлены ли брови. Детям их не трогают.
pub fn trimmed_brows(p: &Person) -> bool {
    p.trimmed_brows && p.age >= TRIMMED
}

/// Усы, которые видны в этом возрасте. Если борода уже с усами, отдельных нет.
pub fn moustache(p: &Person) -> &str {
    if p.sex == Sex::Female || p.age < BEARD || barber::beard_has_moustache(&p.beard) { "none" } else { &p.moustache }
}

/// Насколько выросла борода: у юношей она редкая, полной силы достигает к 25 годам.
pub fn beard_strength(age: f32) -> f32 {
    if age < FIRST_STUBBLE { 0.0 } else { along(&[(FIRST_STUBBLE, 0.25), (BEARD, 0.55), (25.0, 1.0)], age) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(age: f32) -> Person {
        Person { sex: Sex::Male, age, hairstyle: "long".into(), beard: "full".into(), ..Default::default() }
    }

    #[test]
    fn babies_have_neither_hair_nor_beard() {
        let rules = ChildHair::default();
        assert_eq!((hairstyle(&person(1.0), &rules), beard(&person(1.0))), ("bald", "none"));
        assert_eq!((hairstyle(&person(3.0), &rules), beard(&person(12.0))), ("crop", "none"));
        assert_eq!((hairstyle(&person(5.0), &rules), beard(&person(16.0)), beard(&person(30.0))), ("long", "stubble", "full"));
        assert!(scalp(1.0) > 0.2 && scalp(1.0) < 0.5 && scalp(30.0) == 1.0);
        let mut p = person(30.0);
        p.moustache = "walrus".into();
        assert_eq!(moustache(&p), "walrus");
        p.beard = "silk".into();
        assert_eq!(moustache(&p), "none", "у этой бороды усы свои");
    }

    #[test]
    fn stubble_comes_back_after_shaving() {
        let days = [0.0, 1.0, 3.0, 7.0, 14.0, 30.0].map(stubble);
        assert!(days[0] == 0.0 && days.windows(2).all(|w| w[1] > w[0]) && days[2] > 0.3 && days[5] > 0.95, "{days:?}");
        let grown = |sex, age| face_stubble(&Person { sex, age, unshaven: 10.0, ..Default::default() });
        assert!(grown(Sex::Male, 30.0) > 0.7 && grown(Sex::Female, 30.0) == 0.0 && grown(Sex::Male, 12.0) == 0.0);
    }

    #[test]
    fn a_child_keeps_its_own_eyes_and_lips_but_not_the_big_nose() {
        assert!(strength(Slider::EyeSize, 3.0) > 1.0 && strength(Slider::LipFullness, 3.0) > 0.9);
        assert!(strength(Slider::NoseBridge, 3.0) < 0.7);
        for s in Slider::ALL {
            assert_eq!(strength(s, 30.0), 1.0, "{}", s.info().name);
        }
    }
}
