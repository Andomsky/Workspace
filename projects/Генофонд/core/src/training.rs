//! Какие мышцы человек качал. Общий ползунок мускулов говорит, насколько он силён вообще, а эти восемь: где
//! силы больше, а где меньше. Так получается худой человек с широкой спиной или кузнец с большими руками.
//!
//! Нагрузка это жизнь, а не гены: детям она не передаётся. Случайным людям достаётся готовый тип по занятию
//! (`KINDS`), в редакторе его можно изменить и сохранить свой.

use crate::person::{Person, Sex};
use crate::random::Random;
use crate::sliders::Slider;

/// Места, где растут мышцы. Порядок тот же, что у масок в данных модели.
pub const PLACES: [Slider; 8] = [
    Slider::TrainNeck, Slider::TrainShoulders, Slider::TrainChest, Slider::TrainBack, Slider::TrainArms, Slider::TrainCore, Slider::TrainSeat, Slider::TrainLegs,
];

/// На сколько края этих ползунков слабее и сильнее общего. 1 это путь общего ползунка от середины до края. Дельта держит сустав, совсем
/// она не исчезает: без неё рука тонула в торсе («вдавливаются в торс», владелец, 29.12).
const REACH: [(f32, f32); 8] = [(0.95, 0.42), (0.32, 0.60), (0.95, 0.95), (0.60, 0.95), (0.70, 0.95), (0.95, 0.95), (0.95, 0.95), (0.95, 0.95)];
/// Общий перекос всех восьми мест: до первого числа складывается свободно, до второго не доходит. Готовые типы (`KINDS`) дают 0,3–1,5.
const SKEWED: [f32; 2] = [1.40, 1.75];
/// Соседние мышцы работают вместе и далеко не расходятся: по обхватам живых людей разница между ними не больше трёх с половиной
/// отклонений (ANSUR II). Номера мест в `PLACES` и самая большая разница.
const TOGETHER: [(usize, usize, f32); 9] = [(0, 1, 1.0), (1, 2, 1.0), (1, 3, 1.0), (1, 4, 1.0), (2, 3, 1.2), (3, 5, 1.2), (2, 5, 1.2), (5, 6, 1.2), (6, 7, 1.0)];

/// Насколько в каждом месте мышц больше или меньше, чем по общему ползунку. Проявляется с юности.
pub fn shift(p: &Person) -> [f32; 8] {
    let t = ((p.age - 12.0) / 7.0).clamp(0.0, 1.0);
    let mut own: [f32; 8] = std::array::from_fn(|k| { let v = p.signed(PLACES[k]); v * if v < 0.0 { REACH[k].0 } else { REACH[k].1 } * t * t * (3.0 - 2.0 * t) });
    // Верх тела у женщин крепнет слабее мужского: мышц в руках и плечах у них примерно вдвое меньше. Накачанные женские плечи владелец
    // назвал ошибкой.
    if p.sex == Sex::Female {
        [0, 1, 2, 4].into_iter().for_each(|k| own[k] *= if own[k] > 0.0 { 0.60 } else { 1.0 });
    }
    // Слишком разные соседи сходятся поровну, пока разница не станет человеческой.
    for _ in 0..24 {
        for (a, b, most) in TOGETHER {
            let over = own[a] - own[b];
            let back = (over.abs() - most).max(0.0) * 0.5 * over.signum();
            own[a] -= back;
            own[b] += back;
        }
    }
    // Восемь крайностей сразу это уже не человек: общий перекос мышц не больше, чем у самого однобокого из готовых типов.
    let size = own.iter().map(|k| k * k).sum::<f32>().sqrt();
    if size > SKEWED[0] {
        let k = (SKEWED[0] + (SKEWED[1] - SKEWED[0]) * ((size - SKEWED[0]) / (SKEWED[1] - SKEWED[0])).tanh()) / size;
        own.iter_mut().for_each(|v| *v *= k);
    }
    own
}

/// Тип нагрузки: имя, кому и как часто достаётся (мужчины, женщины), сколько мускулов прибавляет вообще и сами
/// ползунки в порядке `PLACES`: шея, плечи, грудь, спина, руки, живот, ягодицы, ноги.
pub struct Kind {
    pub name: &'static str,
    pub often: [f32; 2],
    pub strong: f32,
    pub places: [f32; 8],
}

const fn kind(name: &'static str, often: [f32; 2], strong: f32, places: [f32; 8]) -> Kind {
    Kind { name, often, strong, places }
}

pub const KINDS: [Kind; 14] = [
    kind("Поровну", [8.0, 14.0], 0.0, [50.0; 8]),
    kind("Пахарь", [26.0, 10.0], 8.0, [56.0, 62.0, 46.0, 84.0, 62.0, 66.0, 74.0, 84.0]),
    kind("Жница", [8.0, 24.0], 5.0, [44.0, 58.0, 34.0, 84.0, 68.0, 76.0, 80.0, 62.0]),
    kind("Дровосек", [9.0, 2.0], 9.0, [58.0, 88.0, 62.0, 84.0, 84.0, 86.0, 48.0, 50.0]),
    kind("Носильщик", [8.0, 5.0], 9.0, [96.0, 60.0, 38.0, 84.0, 50.0, 70.0, 78.0, 92.0]),
    kind("Кузнец", [5.0, 1.0], 12.0, [74.0, 92.0, 82.0, 70.0, 97.0, 56.0, 28.0, 22.0]),
    kind("Лучник", [6.0, 2.0], 6.0, [48.0, 82.0, 30.0, 97.0, 70.0, 60.0, 32.0, 28.0]),
    kind("Мечник", [6.0, 1.0], 9.0, [60.0, 86.0, 66.0, 68.0, 86.0, 78.0, 58.0, 66.0]),
    kind("Всадник", [6.0, 3.0], 5.0, [38.0, 36.0, 30.0, 58.0, 34.0, 80.0, 94.0, 96.0]),
    kind("Гребец", [5.0, 1.0], 8.0, [58.0, 84.0, 48.0, 97.0, 90.0, 72.0, 36.0, 46.0]),
    kind("Пастух", [7.0, 8.0], 2.0, [32.0, 30.0, 24.0, 38.0, 28.0, 54.0, 72.0, 94.0]),
    kind("Акробат", [2.0, 4.0], 7.0, [46.0, 78.0, 56.0, 74.0, 68.0, 97.0, 76.0, 74.0]),
    kind("Атлет", [2.0, 1.0], 10.0, [54.0, 95.0, 84.0, 97.0, 72.0, 78.0, 40.0, 40.0]),
    kind("Рукодельник", [6.0, 26.0], -4.0, [38.0, 30.0, 28.0, 32.0, 54.0, 28.0, 32.0, 28.0]),
];

/// Какая часть перекоса типа достаётся случайному человеку: мужчины, женщины. Решение владельца 29.12: нагрузка у случайных
/// людей ровная по всему телу. С полным перекосом выходили накачанные плечи у женщин и толстые руки при узких плечах. В редакторе
/// тип по-прежнему действует целиком.
const EVEN: [f32; 2] = [0.34, 0.26];

/// Даёт случайному человеку тип нагрузки, чуть свой у каждого. Возвращает прибавку к общей силе.
pub fn settle(p: &mut Person, random: &mut Random) -> f32 {
    let sex = (p.sex == Sex::Female) as usize;
    let mut at = random.range(0.0, KINDS.iter().map(|k| k.often[sex]).sum());
    let kind = KINDS.iter().find(|k| {
        at -= k.often[sex];
        at < 0.0
    }).unwrap_or(&KINDS[0]);
    for (slider, value) in PLACES.into_iter().zip(kind.places) {
        // Накачанные плечи у случайных женщин владелец назвал ошибкой, у них предел ниже.
        let top = if p.sex == Sex::Female && slider == Slider::TrainShoulders { 60.0 } else { 70.0 };
        p.set(slider, random.bell(50.0 + (value - 50.0) * EVEN[sex], 3.0).clamp(30.0, top).round());
    }
    kind.strong
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trained_place_is_stronger_only_in_grown_people() {
        let mut p = Person { age: 25.0, ..Default::default() };
        p.set(Slider::TrainBack, 100.0);
        let own = shift(&p);
        assert!(own[3] > 0.9 && own.iter().filter(|k| k.abs() < 1e-6).count() == 7);
        p.age = 10.0;
        assert_eq!(shift(&p), [0.0; 8]);
    }

    /// Соседи, выкрученные в разные стороны, сходятся до человеческой разницы, а один ползунок никого не трогает.
    #[test]
    fn neighbours_never_part_too_far() {
        let mut random = Random::new(3);
        for _ in 0..300 {
            let mut p = Person { age: 30.0, ..Default::default() };
            PLACES.iter().for_each(|s| p.set(*s, if random.range(0.0, 1.0) < 0.5 { 0.0 } else { 100.0 }));
            let own = shift(&p);
            assert!(TOGETHER.iter().all(|(a, b, most)| (own[*a] - own[*b]).abs() < most + 0.02), "{own:?}");
        }
    }

    #[test]
    fn random_people_get_different_loads() {
        let mut random = Random::new(4);
        let people: Vec<Person> = (0..400).map(|_| random.person()).collect();
        let backs = people.iter().filter(|p| p.get(Slider::TrainBack) > 57.0).count();
        let legs = people.iter().filter(|p| p.get(Slider::TrainLegs) > 57.0).count();
        assert!((60..300).contains(&backs) && (40..220).contains(&legs), "спина у {backs}, ноги у {legs}");
    }

    /// Ни у кого из случайных людей одно место не накачано в отрыве от остальных.
    #[test]
    fn random_people_are_loaded_evenly() {
        let mut random = Random::new(9);
        for _ in 0..600 {
            let p = random.person();
            let of = PLACES.map(|s| p.get(s));
            let (low, high) = (of.iter().copied().fold(f32::MAX, f32::min), of.iter().copied().fold(f32::MIN, f32::max));
            assert!(high - low < 38.0, "разница между местами {:.0}", high - low);
            assert!(p.sex == Sex::Male || p.get(Slider::TrainShoulders) < 64.0, "плечи женщины накачаны на {:.0}", p.get(Slider::TrainShoulders));
        }
    }
}
