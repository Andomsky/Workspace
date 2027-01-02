//! Каковы эти люди: сколько рыжих, голубоглазых и курносых, какой рост. Один счёт для всего: для шансов ребёнка у пары, для
//! поколений деревни и для статистики группы.

use crate::genes;
use crate::parts::Part;
use crate::person::{ADULT, Person, Sex};
use crate::sliders::Slider;
use crate::units;
use std::collections::BTreeMap;

/// Одна строка сводки: что считали и доли каждого вида, от частых к редким.
pub struct Row {
    pub name: &'static str,
    pub shares: Vec<(&'static str, f32)>,
}

pub struct Summary {
    pub count: usize,
    /// Цвета, завиток и формы.
    pub rows: Vec<Row>,
    /// Средний рост взрослых и обычный разброс, в сантиметрах: женщины и мужчины.
    pub height: [(f32, f32); 2],
    /// Редкое: доля тех, у кого это есть.
    pub rare: Vec<(&'static str, f32)>,
}

/// Части, у которых есть готовые шаблоны и которые видно сразу.
const SHAPES: [Part; 5] = [Part::Face, Part::Nose, Part::Eyes, Part::Mouth, Part::Body];

/// Виды по числу на ползунке: первый, чей край выше.
fn step(v: f32, kinds: &[(f32, &'static str)]) -> &'static str {
    kinds.iter().find(|k| v < k.0).map_or(kinds[kinds.len() - 1].1, |k| k.1)
}

/// Цвет волос словом.
pub fn hair(p: &Person) -> &'static str {
    if p.get(Slider::HairRed) > 60.0 { "рыжие" } else { step(p.get(Slider::HairDark), &[(40.0, "светлые"), (62.0, "русые"), (80.0, "каштановые"), (101.0, "чёрные")]) }
}

/// Цвет глаз словом.
pub fn eyes(p: &Person) -> &'static str {
    match step(p.get(Slider::EyeDark), &[(35.0, "светлые"), (62.0, "ореховые"), (101.0, "карие")]) {
        "светлые" if p.get(Slider::EyeGreen) >= 60.0 => "зелёные",
        "светлые" => "голубые",
        dark => dark,
    }
}

pub fn skin(p: &Person) -> &'static str {
    step(p.get(Slider::SkinTone), &[(30.0, "тёмная"), (55.0, "коричневая"), (74.0, "смуглая"), (101.0, "светлая")])
}

pub fn curl(p: &Person) -> &'static str {
    step(p.get(Slider::HairCurl), &[(22.0, "прямые"), (48.0, "волнистые"), (74.0, "кудрявые"), (101.0, "мелкие кудри")])
}

pub fn of<'a>(people: impl IntoIterator<Item = &'a Person>) -> Summary {
    let people: Vec<&Person> = people.into_iter().collect();
    let n = people.len().max(1) as f32;
    let shares = |name: &'static str, kind: &dyn Fn(&Person) -> &'static str| {
        let mut found: BTreeMap<&'static str, usize> = BTreeMap::new();
        people.iter().for_each(|p| *found.entry(kind(p)).or_default() += 1);
        let mut shares: Vec<(&'static str, f32)> = found.into_iter().map(|(k, c)| (k, c as f32 / n)).collect();
        shares.sort_by(|a, b| b.1.total_cmp(&a.1));
        Row { name, shares }
    };
    let mut rows = vec![shares("Волосы", &hair), shares("Завиток", &curl), shares("Глаза", &eyes), shares("Кожа", &skin)];
    rows.extend(SHAPES.map(|part| shares(part.name(), &|p| genes::nearest(p, part).name.as_str())));
    let height = [Sex::Female, Sex::Male].map(|sex| {
        let tall: Vec<f32> = people.iter().filter(|p| p.sex == sex && p.age >= ADULT).map(|p| units::height_cm(p)).collect();
        let mean = tall.iter().sum::<f32>() / tall.len().max(1) as f32;
        (mean, (tall.iter().map(|h| (h - mean).powi(2)).sum::<f32>() / tall.len().max(1) as f32).sqrt())
    });
    let has = |s: Slider| people.iter().filter(|p| p.get(s) > 0.5).count() as f32 / n;
    let rare = [("веснушки", Slider::Freckles), ("склонность к ожирению", Slider::ObesityRisk), ("косоглазие", Slider::Squint), ("витилиго", Slider::Vitiligo), ("альбинизм", Slider::Albinism)].map(|(name, s)| (name, has(s))).to_vec();
    Summary { count: people.len(), rows, height, rare }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::random::Random;

    #[test]
    fn shares_add_up_and_know_the_peoples_apart() {
        let mut random = Random::new(3);
        let folk = |k: usize, random: &mut Random| -> Vec<Person> { (0..600).map(|_| random.settler(std::array::from_fn(|i| (i == k) as u8 as f32))).collect() };
        let (african, european) = (folk(0, &mut random), folk(2, &mut random));
        let (a, e) = (of(&african), of(&european));
        for row in a.rows.iter().chain(&e.rows) {
            assert!((row.shares.iter().map(|s| s.1).sum::<f32>() - 1.0).abs() < 1e-3, "{}", row.name);
            assert!(row.shares.windows(2).all(|w| w[0].1 >= w[1].1));
        }
        let share = |s: &Summary, row: &str, kind: &str| s.rows.iter().find(|r| r.name == row).and_then(|r| r.shares.iter().find(|k| k.0 == kind)).map_or(0.0, |k| k.1);
        assert!(share(&a, "Глаза", "карие") > 0.97 && share(&a, "Завиток", "мелкие кудри") > 0.9 && share(&a, "Волосы", "рыжие") == 0.0);
        assert!((0.02..0.10).contains(&share(&e, "Волосы", "рыжие")) && share(&e, "Глаза", "голубые") > 0.2);
        assert!(share(&a, "Нос", "Мягкий") > 0.25 && share(&e, "Нос", "Мягкий") == 0.0, "чужих шаблонов в сводке нет");
        assert!(e.height[1].0 - e.height[0].0 > 9.0 && (4.0..14.0).contains(&e.height[0].1), "{:?}", e.height);
        assert_eq!(of(&[]).count, 0);
    }
}
