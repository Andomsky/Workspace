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

/// Краски для одежды: растительные красители, некрашеный лён и кожа.
pub const DYES: [[u8; 3]; 10] = [
    [74, 104, 140], [128, 52, 48], [74, 106, 74], [190, 150, 78], [104, 78, 116],
    [186, 178, 164], [118, 98, 80], [92, 78, 66], [70, 50, 38], [44, 48, 56],
];

pub const MAX_AGE: f32 = 100.0;
/// С этого возраста персонажа можно показать в белье. Младше он всегда одет.
pub const ADULT: f32 = 18.0;
pub const MAX_MOLES: usize = 10;
/// Через месяц щетина уже не щетина, а короткие волосы: дальше начинается рост причёски.
pub const MAX_UNSHAVEN: f32 = 30.0;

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
#[serde(default, remote = "Self")]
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
    /// Имена из `barber.rs`. Усы отдельно: их выбирают к любой бороде, кроме той, что уже с усами.
    pub hairstyle: String,
    pub beard: String,
    #[serde(default)]
    pub moustache: String,
    /// Сколько дней прошло после бритья и стрижки, от 0 до `MAX_UNSHAVEN`: проступает щетина.
    #[serde(skip_serializing_if = "is_zero")]
    pub unshaven: f32,
    /// Брови подправлены: чуть тоньше и ровнее, форма та же. Это уход, как причёска, и детям он не передаётся.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub trimmed_brows: bool,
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
            hairstyle: "long".into(),
            beard: "none".into(),
            moustache: "none".into(),
            unshaven: 0.0,
            trimmed_brows: false,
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

    /// Меняет одну долю внешности. Доли всегда дают 100%, поэтому остальные уступают ей место: сначала те,
    /// которых человек не трогал, и только потом отмеченные в `kept`.
    pub fn set_ancestry(&mut self, index: usize, share: f32, kept: [bool; 3]) {
        self.ancestry = with_share(self.ancestry, index, share, kept);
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

    /// Меняет одну долю основы у одной части, по тем же правилам.
    pub fn set_base_share(&mut self, part: Part, index: usize, share: f32, kept: [bool; 3]) {
        self.set_base(part, with_share(self.base(part), index, share, kept));
    }

    /// Одинаковы ли доли народов у этой части внешности. Сохранение и загрузка могут изменить последнюю цифру, её не считаем.
    pub fn same_base(&self, other: &Person, part: Part) -> bool {
        self.base(part).iter().zip(other.base(part)).all(|(a, b)| (a - b).abs() < 0.002)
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

impl Serialize for Person {
    fn serialize<S: Serializer>(&self, out: S) -> Result<S::Ok, S::Error> {
        Person::serialize(self, out)
    }
}

impl<'de> Deserialize<'de> for Person {
    fn deserialize<D: Deserializer<'de>>(input: D) -> Result<Person, D::Error> {
        let mut p = Person::deserialize(input)?;
        p.renew();
        Ok(p)
    }
}

impl Person {
    /// Переводит персонажей, сохранённых раньше. Усы были видом бороды, лысина отдельной причёской.
    fn renew(&mut self) {
        let old = self.moustache.is_empty();
        if old {
            let only = ["moustache", "handlebar", "walrus", "pencil"].contains(&self.beard.as_str());
            let with = ["short", "medium", "full", "long", "forked", "braided"].contains(&self.beard.as_str());
            self.moustache = if only { std::mem::replace(&mut self.beard, "none".into()) } else if with { "moustache".into() } else { "none".into() };
        }
        if old {
            // Наклон глаз и складки века стояли наоборот, а внутренний уголок был перепутан с внешним.
            // Переворачиваем числа, и лицо остаётся прежним.
            for s in [Slider::EyeTilt, Slider::LidAngle] {
                self.set(s, 100.0 - self.get(s));
            }
            self.values.swap(Slider::EyeInnerCorner as usize, Slider::EyeOuterCorner as usize);
        }
        // Столько лет назад начал лысеть тот, у кого сейчас залысины или один венчик.
        if let Some(years) = [("receding", 14.0), ("balding", 32.0)].iter().find(|s| s.0 == self.hairstyle).map(|s| s.1) {
            self.hairstyle = "crop".into();
            self.set(Slider::Balding, (95.0 - self.age + years) / 0.8);
        }
    }
}

fn is_zero(v: &f32) -> bool {
    *v < 0.05
}

fn is_human(race: &str) -> bool {
    race == "human"
}

fn with_share(shares: [f32; 3], index: usize, share: f32, kept: [bool; 3]) -> [f32; 3] {
    let share = share.clamp(0.0, 1.0);
    let left = 1.0 - share;
    // Остальные доли с такой пометкой: сколько их и сколько у них вместе.
    let others = |kind: bool| (0..3).filter(move |&i| i != index && kept[i] == kind);
    let sum = |kind: bool| -> f32 { others(kind).map(|i| shares[i]).sum() };
    let held = if others(false).count() > 0 { sum(true).min(left) } else { left };
    std::array::from_fn(|i| {
        if i == index {
            return share;
        }
        let (room, whole) = (if kept[i] { held } else { left - held }, sum(kept[i]));
        if whole > 1e-4 { shares[i] / whole * room } else { room / others(kept[i]).count() as f32 }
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
            p.set_ancestry(i, share, [false; 3]);
            assert!((p.ancestry.iter().sum::<f32>() - 1.0).abs() < 1e-5, "{:?}", p.ancestry);
            assert!((p.ancestry[i] - share).abs() < 1e-5);
        }
    }

    #[test]
    fn shares_set_by_hand_give_way_last() {
        let mut p = Person { ancestry: [0.3, 0.0, 0.7], ..Default::default() };
        // Первую долю поставили руками: место второй уступает третья.
        p.set_ancestry(1, 0.4, [true, false, false]);
        assert!(p.ancestry.iter().zip([0.3, 0.4, 0.3]).all(|(a, b)| (a - b).abs() < 1e-5), "{:?}", p.ancestry);
        // Третьей больше нет, и приходится брать у первой.
        p.set_ancestry(1, 0.9, [true, false, false]);
        assert!(p.ancestry.iter().zip([0.1, 0.9, 0.0]).all(|(a, b)| (a - b).abs() < 1e-5), "{:?}", p.ancestry);
        // Обе остальные поставлены руками: делят остаток, как делили.
        let mut p = Person { ancestry: [0.3, 0.1, 0.6], ..Default::default() };
        p.set_ancestry(2, 0.2, [true, true, true]);
        assert!(p.ancestry.iter().zip([0.6, 0.2, 0.2]).all(|(a, b)| (a - b).abs() < 1e-5), "{:?}", p.ancestry);
    }

    #[test]
    fn a_part_keeps_its_own_base_until_it_matches_the_face() {
        let mut p = Person { ancestry: [0.0, 1.0, 0.0], ..Default::default() };
        p.set_base(Part::Nose, [1.0, 0.0, 0.0]);
        assert_eq!((p.base(Part::Nose), p.base(Part::Mouth)), ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]));
        p.set_base_share(Part::Nose, 1, 1.0, [false; 3]);
        assert!(p.bases.is_empty(), "основа совпала с лицом, отдельная не нужна");
        p.set_base(Part::HairColor, [1.0, 0.0, 0.0]);
        assert!(p.bases.is_empty(), "у цвета основы нет");
    }

    #[test]
    fn people_saved_before_separate_moustaches_look_the_same() {
        let load = |json: &str| -> Person { serde_json::from_str(json).unwrap() };
        let p = load(r#"{"beard":"walrus","hairstyle":"balding","age":60,"sex":"male"}"#);
        assert_eq!((p.beard.as_str(), p.moustache.as_str(), p.hairstyle.as_str()), ("none", "walrus", "crop"));
        assert!(crate::Balding::of(&p).bare() > 0.8, "лысина осталась лысиной");
        let p = load(r#"{"values":{"eye_tilt":80,"eye_inner_corner":10}}"#);
        assert_eq!((p.get(Slider::EyeTilt), p.get(Slider::EyeInnerCorner), p.get(Slider::EyeOuterCorner)), (20.0, 50.0, 10.0), "наклон глаз был перевёрнут");
        assert_eq!(load(r#"{"beard":"full"}"#).moustache, "moustache");
        let chosen = Person { beard: "full".into(), moustache: "none".into(), ..Default::default() };
        assert_eq!(load(&serde_json::to_string(&chosen).unwrap()), chosen, "сбритые усы не возвращаются");
    }

    #[test]
    fn unknown_and_broken_values_do_not_break_loading() {
        let p: Person = serde_json::from_str(r#"{"values":{"nose_length":140,"removed_slider":3},"new_field":1}"#).unwrap();
        assert_eq!(p.get(Slider::NoseLength), 100.0);
        assert_eq!(p.age, 25.0);
    }
}
