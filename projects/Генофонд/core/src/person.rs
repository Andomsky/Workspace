//! Персонаж: значения всех ползунков и то, что меняется при жизни.

use crate::parts::Part;
use crate::race::Race;
use crate::sliders::{COUNT, Role, Slider};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sex {
    Female,
    Male,
}

/// Причёски: имя для файлов и название. Линии прядей лежат в данных модели под теми же именами.
pub const HAIRSTYLES: [(&str, &str); 46] = [
    ("bald", "Без волос"), ("buzz", "Ёжик"), ("crop", "Короткая"), ("caesar", "Цезарь"), ("undercut", "Выбритые виски"), ("side", "Набок"),
    ("quiff", "Кок"), ("spiky", "Торчком"), ("messy", "Растрёпанные"), ("back", "Назад"), ("pixie", "Пикси"), ("bowl", "Под горшок"), ("mohawk", "Ирокез"),
    ("receding", "С залысинами"), ("balding", "Лысина"), ("monk", "Тонзура"),
    ("fringe", "С чёлкой"), ("bob", "Каре"), ("bobfringe", "Каре с чёлкой"), ("shoulder", "До плеч"), ("wavy", "Волны"), ("backlong", "Назад до плеч"),
    ("long", "Длинные"), ("longfringe", "Длинные с чёлкой"), ("longwavy", "Длинные волны"), ("longside", "Длинные набок"), ("halfup", "Полухвост"),
    ("ponytail", "Хвост"), ("lowpony", "Низкий хвост"), ("topknot", "Узел на макушке"), ("highbun", "Высокий пучок"), ("bun", "Пучок"), ("lowbun", "Низкий пучок"),
    ("braid", "Коса"), ("sidebraid", "Коса на плече"), ("twobraids", "Две косы"), ("crownbraid", "Коса венцом"),
    ("shortcurls", "Короткие кудри"), ("curly", "Кудри"), ("longcurls", "Длинные кудри"), ("shortafro", "Короткое афро"), ("afro", "Афро"), ("puffs", "Два шара"),
    ("cornrows", "Косички по голове"), ("boxbraids", "Афрокосы"), ("locs", "Дреды"),
];
/// Полки, по которым причёски разложены в редакторе: название и номер первой причёски.
pub const SHELVES: [(&str, usize); 6] = [("Короткие", 0), ("С лысиной", 13), ("Средние", 16), ("Длинные", 22), ("Собранные", 26), ("Кудри и афро", 37)];

/// На какой полке лежит причёска с этим номером.
pub fn shelf(style: usize) -> usize {
    SHELVES.iter().rposition(|s| s.1 <= style).unwrap_or(0)
}

/// Бороды и усы.
pub const BEARDS: [(&str, &str); 18] = [
    ("none", "Нет"), ("stubble", "Щетина"), ("short", "Короткая"), ("medium", "Средняя"), ("full", "Полная"), ("long", "Длинная"), ("forked", "Раздвоенная"), ("braided", "Заплетённая"),
    ("goatee", "Эспаньолка"), ("circle", "Вокруг рта"), ("vandyke", "Клинышком"), ("chinstrap", "По краю челюсти"), ("sideburns", "Бакенбарды"), ("wisp", "Редкая прядь"),
    ("moustache", "Усы"), ("handlebar", "Закрученные усы"), ("walrus", "Моржовые усы"), ("pencil", "Тонкие усы"),
];

/// Краски для одежды: растительные красители, некрашеный лён и кожа.
pub const DYES: [[u8; 3]; 10] = [
    [74, 104, 140], [128, 52, 48], [74, 106, 74], [190, 150, 78], [104, 78, 116],
    [186, 178, 164], [118, 98, 80], [92, 78, 66], [70, 50, 38], [44, 48, 56],
];

pub const MAX_AGE: f32 = 100.0;
/// С этого возраста персонажа можно показать в белье. Младше он всегда одет.
pub const ADULT: f32 = 18.0;
pub const MAX_MOLES: usize = 10;

/// Родинка с точным местом: точка на теле нейтрального человека, в десятках сантиметров.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Mole {
    pub at: [f32; 3],
    /// Радиус в миллиметрах.
    pub size: f32,
}

/// Насколько тон, форма или другой признак должны разойтись, чтобы это было заметно.
pub const NOTICEABLE: f32 = 20.0;
/// Сколько заметных отличий нужно, чтобы люди не были двойниками.
pub const DIFFERENCES: usize = 3;

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Person {
    pub name: String,
    #[serde(skip_serializing_if = "is_human")]
    pub race: String,
    pub sex: Sex,
    /// Возраст в годах, от 1 до `MAX_AGE`.
    pub age: f32,
    /// Полнота: 0 истощён, 50 обычный, 100 очень полный. В килограммы переводит движок.
    pub weight: f32,
    pub muscle: f32,
    /// Доли типов внешности: african, east_asian, european. В сумме 1.
    pub ancestry: [f32; 3],
    /// Части со своей основой, не как у всего лица: например, нос от другого народа.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub bases: BTreeMap<Part, [f32; 3]>,
    pub hairstyle: String,
    pub beard: String,
    /// Родовые родинки: каждая на своём месте, как татуировка. Не больше `MAX_MOLES`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub moles: Vec<Mole>,
    /// Цвета одежды: туника, штаны, сапоги.
    pub clothes: [[u8; 3]; 3],
    #[serde(serialize_with = "save_values", deserialize_with = "load_values")]
    pub values: [f32; COUNT],
}

impl Default for Person {
    fn default() -> Self {
        Person {
            name: String::new(),
            race: "human".into(),
            sex: Sex::Female,
            age: 25.0,
            weight: 50.0,
            muscle: 50.0,
            ancestry: [0.0, 0.0, 1.0],
            bases: BTreeMap::new(),
            hairstyle: "bob".into(),
            beard: "none".into(),
            moles: vec![],
            clothes: [[74, 104, 140], [92, 78, 66], [70, 50, 38]],
            values: Slider::ALL.map(|s| s.info().default),
        }
    }
}

impl Person {
    pub fn get(&self, slider: Slider) -> f32 {
        self.values[slider as usize]
    }

    pub fn set(&mut self, slider: Slider, value: f32) {
        self.values[slider as usize] = value.clamp(0.0, 100.0);
    }

    /// Отклонение ползунка от середины: -1..=1.
    pub fn signed(&self, slider: Slider) -> f32 {
        (self.get(slider) - 50.0) / 50.0
    }

    pub fn race(&self) -> &'static Race {
        Race::of(&self.race)
    }

    /// Меняет одну долю внешности, остальные делят остаток в прежней пропорции.
    pub fn set_ancestry(&mut self, index: usize, share: f32) {
        self.ancestry = with_share(self.ancestry, index, share);
    }

    /// Основа части лица: своя или как у всего лица.
    pub fn base(&self, part: Part) -> [f32; 3] {
        self.bases.get(&part).copied().unwrap_or(self.ancestry)
    }

    /// Даёт части свою основу. Если она такая же, как у всего лица, отдельно её не храним.
    pub fn set_base(&mut self, part: Part, base: [f32; 3]) {
        if base.iter().zip(self.ancestry).all(|(a, b)| (a - b).abs() < 0.005) {
            self.bases.remove(&part);
        } else if part.has_base() {
            self.bases.insert(part, base);
        }
    }

    /// Меняет одну долю основы у одной части.
    pub fn set_base_share(&mut self, part: Part, index: usize, share: f32) {
        self.set_base(part, with_share(self.base(part), index, share));
    }

    /// Врождённые черты, которые заметно отличаются у двух людей.
    pub fn differences(&self, other: &Person) -> Vec<Slider> {
        Slider::ALL.into_iter().filter(|s| s.compares() && (self.get(*s) - other.get(*s)).abs() >= NOTICEABLE).collect()
    }

    /// Двойники: заметно отличаются меньше трёх врождённых черт.
    pub fn is_double(&self, other: &Person) -> bool {
        Slider::ALL.iter().filter(|s| s.compares() && (self.get(**s) - other.get(**s)).abs() >= NOTICEABLE).take(DIFFERENCES).count() < DIFFERENCES
    }

    /// Возвращает черты раздела или всего человека к средним значениям.
    pub fn reset(&mut self, which: impl Fn(Slider) -> bool) {
        for s in Slider::ALL.into_iter().filter(|s| which(*s)) {
            self.set(s, s.info().default);
        }
    }
}

fn is_human(race: &str) -> bool {
    race == "human"
}

fn with_share(shares: [f32; 3], index: usize, share: f32) -> [f32; 3] {
    let share = share.clamp(0.0, 1.0);
    let rest: f32 = (0..3).filter(|&i| i != index).map(|i| shares[i]).sum();
    std::array::from_fn(|i| {
        if i == index { share } else if rest > 1e-4 { shares[i] / rest * (1.0 - share) } else { (1.0 - share) / 2.0 }
    })
}

/// В файл попадают только ползунки, которые сдвинуты с обычного значения.
/// Имена вместо номеров: новые ползунки не испортят старые файлы.
fn save_values<S: Serializer>(values: &[f32; COUNT], out: S) -> Result<S::Ok, S::Error> {
    Slider::ALL
        .into_iter()
        .filter(|s| (values[*s as usize] - s.info().default).abs() > 0.05)
        .map(|s| (s.info().id, (values[s as usize] * 10.0).round() / 10.0))
        .collect::<BTreeMap<_, _>>()
        .serialize(out)
}

fn load_values<'de, D: Deserializer<'de>>(input: D) -> Result<[f32; COUNT], D::Error> {
    let saved = BTreeMap::<String, f32>::deserialize(input)?;
    let mut values = Slider::ALL.map(|s| s.info().default);
    for (id, value) in saved {
        if let Some(s) = Slider::from_id(&id).filter(|_| value.is_finite()) {
            values[s as usize] = value.clamp(0.0, 100.0);
        }
    }
    Ok(values)
}

/// Число основных врождённых черт.
pub fn main_traits() -> usize {
    Slider::ALL.iter().filter(|s| s.info().role == Role::Main).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_hairstyle_lies_on_its_shelf() {
        let of = |name: &str| SHELVES[shelf(HAIRSTYLES.iter().position(|s| s.0 == name).unwrap())].0;
        assert_eq!([of("bald"), of("mohawk"), of("receding"), of("monk"), of("fringe"), of("backlong"), of("long"), of("longside"), of("halfup"), of("crownbraid"), of("shortcurls"), of("locs")],
            ["Короткие", "Короткие", "С лысиной", "С лысиной", "Средние", "Средние", "Длинные", "Длинные", "Собранные", "Собранные", "Кудри и афро", "Кудри и афро"]);
        for list in [&HAIRSTYLES[..], &BEARDS[..]] {
            let names: std::collections::HashSet<&str> = list.iter().flat_map(|s| [s.0, s.1]).collect();
            assert_eq!(names.len(), list.len() * 2, "одинаковые имена");
        }
    }

    #[test]
    fn small_or_few_changes_make_a_double() {
        let a = Person::default();
        let mut b = a.clone();
        b.set(Slider::NoseLength, 90.0);
        b.set(Slider::JawWidth, 10.0);
        b.set(Slider::EyeSize, 60.0); // меньше ступени, не считается
        b.set(Slider::HairDark, 5.0); // цвет волос не считается
        b.weight = 95.0;
        assert_eq!(a.differences(&b).len(), 2);
        assert!(a.is_double(&b));
        b.set(Slider::SkinTone, a.get(Slider::SkinTone) - 20.0);
        assert!(!a.is_double(&b), "тон кожи от 20 единиц считается отличием");
    }

    #[test]
    fn there_are_exactly_28_main_traits() {
        assert_eq!(main_traits(), 28);
    }

    #[test]
    fn ancestry_shares_always_sum_to_one() {
        let mut p = Person::default();
        for (i, share) in [(0, 0.5), (1, 0.7), (2, 0.0), (0, 1.0), (1, 0.25)] {
            p.set_ancestry(i, share);
            assert!((p.ancestry.iter().sum::<f32>() - 1.0).abs() < 1e-5, "{:?}", p.ancestry);
            assert!((p.ancestry[i] - share).abs() < 1e-5);
        }
    }

    #[test]
    fn a_part_keeps_its_own_base_until_it_matches_the_face() {
        let mut p = Person { ancestry: [0.0, 1.0, 0.0], ..Default::default() };
        p.set_base(Part::Nose, [1.0, 0.0, 0.0]);
        assert_eq!((p.base(Part::Nose), p.base(Part::Mouth)), ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]));
        p.set_base_share(Part::Nose, 1, 1.0);
        assert!(p.bases.is_empty(), "основа совпала с лицом, отдельная не нужна");
        p.set_base(Part::HairColor, [1.0, 0.0, 0.0]);
        assert!(p.bases.is_empty(), "у цвета основы нет");
    }

    #[test]
    fn unknown_and_broken_values_do_not_break_loading() {
        let p: Person = serde_json::from_str(r#"{"values":{"nose_length":140,"removed_slider":3},"new_field":1}"#).unwrap();
        assert_eq!(p.get(Slider::NoseLength), 100.0);
        assert_eq!(p.age, 25.0);
    }
}
