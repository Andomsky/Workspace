//! Куда уходит жир. Общее количество жира задаёт вес, а гены решают, в какие места он ляжет.
//!
//! Четыре обычных типа: равномерный, «яблоко» (мягкий живот, бока, спина), «пивной живот»
//! (твёрдый и круглый, ноги худые) и «груша» (бёдра, ягодицы). Это не отдельные режимы, а разные
//! положения одних и тех же ползунков. Откуда числа: KNOWLEDGE.md, «Типы полноты».

use crate::parts::Part;
use crate::person::{ADULT, Person, Sex};
use crate::sliders::Slider;

/// Места, между которыми делится жир. Порядок тот же, что у масок в данных модели.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    Belly,
    Sides,
    Thighs,
    Buttocks,
    Limbs,
    Face,
    Chest,
}

pub const PLACES: [(Place, Slider); 7] = [
    (Place::Belly, Slider::Belly), (Place::Sides, Slider::Sides), (Place::Thighs, Slider::Thighs), (Place::Buttocks, Slider::Buttocks),
    (Place::Limbs, Slider::Limbs), (Place::Face, Slider::FaceFat), (Place::Chest, Slider::Breast),
];

/// Во сколько раз крайний ползунок меняет долю места: e в этой степени. Подобрано так, чтобы
/// отношение талии к бёдрам у случайных людей разнилось как в настоящих обмерах.
const PULL: f32 = 0.50;
/// Насколько далеко от середины могут уйти все семь ползунков вместе: до первого числа складываются свободно, до второго не доходят.
const SKEWED: [f32; 2] = [1.45, 1.80];

/// Насколько виден тип при такой полноте. У худых прятать нечего, сильнее всего тип заметен при
/// явной полноте, а у огромных жир заполняет всё, и разница гаснет.
pub fn visible(weight: f32) -> f32 {
    let table = [(0.0, 0.04), (20.0, 0.16), (50.0, 0.50), (70.0, 0.95), (84.0, 1.15), (100.0, 0.75)];
    let next = table.iter().position(|t| t.0 >= weight).unwrap_or(table.len() - 1).max(1);
    let (a, b) = (table[next - 1], table[next]);
    a.1 + (b.1 - a.1) * ((weight - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)
}

fn ramp(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Склонность места принимать жир: гены, пол, возраст и народ. 0 значит «как обычно».
fn leaning(p: &Person, place: Place, slider: Slider) -> f32 {
    use Place::*;
    let own = p.signed(slider);
    let female = p.sex == Sex::Female;
    let own = match place {
        // До 18 лет фигура нейтральная: жир ложится ровно.
        Thighs | Buttocks | Chest if p.age < ADULT => 0.0,
        // Жир столбами на ногах и руках бывает почти только у женщин.
        Limbs if !female => own.min(0.4 * own),
        Limbs => own.min(0.75 * own),
        // У женщин размер груди это отдельная форма, от жира на груди он зависит мало.
        Chest if female => 0.25 * own,
        _ => own,
    };
    // После менопаузы жир уходит с бёдер в живот, у мужчин живот растёт раньше и медленнее.
    let change = if female { ramp(46.0, 62.0, p.age) } else { 0.75 * ramp(30.0, 65.0, p.age) };
    let ageing = change * match place { Belly => 0.26, Sides => 0.14, Thighs => -0.20, Buttocks => -0.16, _ => 0.0 };
    // Глубокая старость: руки и ноги тонкие, что осталось, лежит на животе.
    let frail = ramp(72.0, 92.0, p.age) * match place { Limbs => -0.45, Belly => 0.08, _ => 0.0 };
    let [african, asian, _] = p.base(Part::Body);
    let people = asian * match place { Belly => 0.15, Thighs => -0.12, Buttocks => -0.15, _ => 0.0 }
        + african * match place { Belly => -0.15, Buttocks => 0.20, Thighs => 0.05, _ => 0.0 };
    own * PULL + ageing + frail + people
}

/// На сколько больше или меньше жира в каждом месте, чем у обычного человека того же веса.
/// `volume`: какая доля жира лежит в месте обычно. Общее количество не меняется, поэтому и вес тоже.
pub fn shift(p: &Person, volume: [f32; 7]) -> [f32; 7] {
    // Семь крайностей сразу не складываются: общий перекос не больше, чем у самых ярких из готовых типов.
    let size = PLACES.iter().map(|(_, s)| p.signed(*s).powi(2)).sum::<f32>().sqrt();
    let calm = if size > SKEWED[0] { (SKEWED[0] + (SKEWED[1] - SKEWED[0]) * ((size - SKEWED[0]) / (SKEWED[1] - SKEWED[0])).tanh()) / size } else { 1.0 };
    let pull = PLACES.map(|(place, slider)| (leaning(p, place, slider) * calm).exp());
    let total: f32 = pull.iter().zip(volume).map(|(w, v)| w * v).sum::<f32>() / volume.iter().sum::<f32>();
    // У детей жир лежит почти одинаково, тип проявляется с взрослением.
    let grown = 0.30 + 0.70 * ramp(10.0, 19.0, p.age);
    pull.map(|w| (w / total - 1.0) * visible(p.weight) * grown)
}

/// Насколько живот свисает: 0 держится, 1 лежит фартуком на бёдрах, больше 1 ниже. Тянет сам вес,
/// а с возрастом кожа его уже не держит. Твёрдый «пивной» живот смолоду висит меньше.
pub fn hang(p: &Person) -> f32 {
    let size = ((p.weight - 50.0) / 50.0).clamp(0.0, 1.0);
    let loose = ramp(30.0, 85.0, p.age);
    let firm = 1.0 - 0.35 * p.signed(Slider::Belly).max(0.0) * (1.0 - loose);
    let skin = 1.0 + 0.30 * p.signed(Slider::AgeSag);
    (size.powf(0.9) * (0.40 + 0.60 * loose) * firm + 1.1 * (size - 0.6).max(0.0)) * skin
}

/// Насколько туго кожа держит живот: 1 как мяч, около 0 он уже оттянут вниз, −0,8 висит мешком.
pub fn firmness(p: &Person) -> f32 {
    let hang = hang(p);
    (0.22 - 1.5 * hang / (1.0 + 0.55 * hang)).max(-0.8)
}

/// Сколько от ползунка груди видно на теле. Только у взрослых женщин.
pub fn breast(p: &Person) -> f32 {
    if p.sex != Sex::Female || p.age < ADULT {
        return 0.0;
    }
    p.signed(Slider::Breast) * ramp(ADULT - 0.5, ADULT + 3.0, p.age) * (0.70 + 0.006 * p.weight)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVEN: [f32; 7] = [0.16, 0.20, 0.24, 0.10, 0.14, 0.04, 0.12];

    fn person(weight: f32, values: &[(Slider, f32)]) -> Person {
        let mut p = Person { weight, sex: Sex::Male, ..Default::default() };
        values.iter().for_each(|(s, v)| p.set(*s, *v));
        p
    }

    #[test]
    fn total_fat_stays_the_same_wherever_it_goes() {
        for weight in [10.0, 50.0, 85.0, 100.0] {
            let d = shift(&person(weight, &[(Slider::Belly, 100.0), (Slider::Thighs, 5.0), (Slider::Breast, 80.0)]), EVEN);
            let sum: f32 = d.iter().zip(EVEN).map(|(d, v)| d * v).sum();
            assert!(sum.abs() < 1e-4, "лишний жир: {sum}");
        }
    }

    #[test]
    fn the_type_shows_most_in_the_stout_and_fades_in_the_huge() {
        let belly = |weight| shift(&person(weight, &[(Slider::Belly, 95.0)]), EVEN)[0];
        assert!(belly(5.0) < 0.15 * belly(84.0));
        assert!(belly(50.0) < belly(84.0) && belly(100.0) < 0.8 * belly(84.0));
    }

    #[test]
    fn after_fifty_a_womans_fat_moves_to_the_belly() {
        let at = |age| shift(&Person { sex: Sex::Female, age, weight: 70.0, ..Default::default() }, EVEN);
        assert!(at(65.0)[0] > at(35.0)[0] + 0.1 && at(65.0)[2] < at(35.0)[2] - 0.08);
    }

    #[test]
    fn a_belly_hangs_lower_with_weight_and_age() {
        let at = |weight, age| hang(&Person { weight, age, ..Default::default() });
        assert_eq!(at(45.0, 60.0), 0.0);
        assert!(at(80.0, 70.0) > 2.0 * at(80.0, 25.0) && at(100.0, 70.0) > at(80.0, 70.0) + 0.5);
    }

    #[test]
    fn nothing_grows_before_adulthood() {
        let mut p = Person { sex: Sex::Female, age: 15.0, ..Default::default() };
        p.set(Slider::Breast, 100.0);
        assert_eq!(breast(&p), 0.0);
    }
}
