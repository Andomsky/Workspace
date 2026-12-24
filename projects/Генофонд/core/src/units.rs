//! Перевод ползунков в сантиметры и обратно, рост детей.

use crate::person::{Person, Sex};
use crate::sliders::Slider;

/// Средний рост взрослых и сколько сантиметров даёт край ползунка.
const MEAN: [f32; 2] = [164.0, 177.0];
const SPAN: f32 = 27.0;

/// Доля взрослого роста по годам: женщины, мужчины. Между точками линейно.
const GROWTH: [(f32, f32, f32); 15] = [
    (1.0, 0.455, 0.430), (2.0, 0.530, 0.500), (3.0, 0.583, 0.545), (4.0, 0.627, 0.583),
    (6.0, 0.705, 0.655), (8.0, 0.780, 0.722), (10.0, 0.848, 0.782), (12.0, 0.927, 0.843),
    (14.0, 0.981, 0.926), (16.0, 0.997, 0.981), (18.0, 1.0, 0.997), (20.0, 1.0, 1.0),
    (50.0, 1.0, 1.0), (75.0, 0.982, 0.984), (100.0, 0.950, 0.955),
];

pub fn growth(sex: Sex, age: f32) -> f32 {
    let pick = |row: &(f32, f32, f32)| if sex == Sex::Female { row.1 } else { row.2 };
    let next = GROWTH.iter().position(|r| r.0 >= age).unwrap_or(GROWTH.len() - 1).max(1);
    let (a, b) = (&GROWTH[next - 1], &GROWTH[next]);
    let t = ((age - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
    pick(a) + (pick(b) - pick(a)) * t
}

/// Рост в сантиметрах в текущем возрасте.
pub fn height_cm(p: &Person) -> f32 {
    (MEAN[(p.sex == Sex::Male) as usize] + p.signed(Slider::Height) * SPAN) * growth(p.sex, p.age)
}

/// Ставит рост в сантиметрах. Возвращает то, что получилось: за пределы ползунка не выйти.
pub fn set_height_cm(p: &mut Person, cm: f32) -> f32 {
    let adult = cm / growth(p.sex, p.age);
    p.set(Slider::Height, 50.0 + (adult - MEAN[(p.sex == Sex::Male) as usize]) / SPAN * 50.0);
    height_cm(p)
}

/// «1 год», «3 года», «25 лет».
pub fn years(age: f32) -> String {
    let n = age.round() as i32;
    let word = match (n % 10, n % 100) {
        (_, 11..=14) => "лет",
        (1, _) => "год",
        (2..=4, _) => "года",
        _ => "лет",
    };
    format!("{n} {word}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn height_round_trips_at_any_age() {
        for age in [1.0, 5.0, 12.0, 25.0, 80.0] {
            let mut p = Person { age, sex: Sex::Male, ..Default::default() };
            let want = height_cm(&p) * 1.05;
            assert!((set_height_cm(&mut p, want) - want).abs() < 0.1, "{age}");
        }
        let mut p = Person::default();
        assert_eq!(set_height_cm(&mut p, 500.0), 191.0);
    }

    #[test]
    fn children_grow_and_old_people_shrink() {
        let at = |age| growth(Sex::Female, age);
        assert!(at(1.0) < at(5.0) && at(5.0) < at(12.0) && at(12.0) < at(25.0) && at(90.0) < at(50.0));
        assert_eq!(at(120.0), at(100.0));
    }

    #[test]
    fn russian_years() {
        let all: Vec<_> = [1.0, 2.0, 5.0, 11.0, 21.0, 24.0, 90.0].map(years).into();
        assert_eq!(all, ["1 год", "2 года", "5 лет", "11 лет", "21 год", "24 года", "90 лет"]);
    }
}
