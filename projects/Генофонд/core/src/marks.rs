//! Отметины на коже: веснушки, обычные родинки и витилиго. Здесь правила: сколько их, какого они
//! рисунка и как это меняется с возрастом. Места на коже выбирает движок (engine/src/marks.rs).
//! Источники и числа: KNOWLEDGE.md, «Отметины на коже».

use crate::person::Person;
use crate::random::Random;
use crate::sliders::Slider;

/// Рисунок родинок. Номер вида это место значения ползунка `MoleKind` среди равных отрезков.
pub const MOLE_KINDS: [&str; 6] = ["Вразброс", "Созвездием", "Дорожкой", "На одной стороне", "У рта и глаз", "Шея и плечи"];
pub const FRECKLE_KINDS: [&str; 6] = ["Нос и щёки", "Только нос", "Только щёки", "Всё лицо", "Лоб и щёки", "Лицо, плечи и руки"];
pub const VITILIGO_KINDS: [&str; 5] = ["По всему телу", "Лицо и кисти", "С одной стороны", "Одиночные пятна", "Россыпью"];

/// Больше стольких обычных родинок сразу не рисуем.
pub const MOST_MOLES: usize = 54;
/// Витилиго бывает у 0,5–2% людей. У стартовых жителей берём нижнюю границу: владелец просил, чтобы это была редкость.
pub const VITILIGO_CHANCE: f32 = 0.006;

/// Какой из `count` видов выбран ползунком.
pub fn kind(value: f32, count: usize) -> usize {
    ((value / 100.0 * count as f32) as usize).min(count - 1)
}

/// Значение ползунка в середине отрезка этого вида.
pub fn value(kind: usize, count: usize) -> f32 {
    ((kind as f32 + 0.5) / count as f32 * 100.0).round()
}

fn along(table: &[(f32, f32)], age: f32) -> f32 {
    let next = table.iter().position(|a| a.0 >= age).unwrap_or(table.len() - 1).max(1);
    let (a, b) = (table[next - 1], table[next]);
    a.1 + (b.1 - a.1) * ((age - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)
}

/// Сколько обычных родинок сейчас. Они прибавляются до 25 лет, у стариков часть бледнеет.
pub fn moles(p: &Person) -> usize {
    let grown = along(&[(1.0, 0.04), (6.0, 0.25), (14.0, 0.55), (25.0, 1.0), (55.0, 1.0), (90.0, 0.7)], p.age);
    (p.get(Slider::Moles) / 100.0 * MOST_MOLES as f32 * grown).round() as usize
}

/// Насколько видны веснушки: появляются в 2-3 года, ярче всего у подростков, потом бледнеют. У белого альбиноса их не бывает: нет краски.
pub fn freckles(p: &Person) -> f32 {
    let paint = 1.0 - crate::albinism::Signs::of(p).pale_moles;
    paint * p.get(Slider::Freckles) / 100.0 * along(&[(2.0, 0.0), (4.0, 0.5), (9.0, 1.0), (30.0, 1.0), (60.0, 0.65), (90.0, 0.4)], p.age)
}

/// Сколько веснушек на носу, щеках, лбу, подбородке и теле, от 0 до 1.
pub fn freckle_places(p: &Person) -> [f32; 5] {
    [
        [1.0, 0.9, 0.20, 0.05, 0.0], [1.0, 0.12, 0.0, 0.0, 0.0], [0.10, 1.0, 0.0, 0.0, 0.0],
        [1.0, 1.0, 0.85, 0.75, 0.25], [0.45, 0.9, 0.95, 0.0, 0.0], [0.9, 0.95, 0.55, 0.40, 1.0],
    ][kind(p.get(Slider::FreckleKind), FRECKLE_KINDS.len())]
}

/// Отметины стартового жителя.
pub fn settle(p: &mut Person, random: &mut Random) {
    let any = |random: &mut Random| random.range(0.0, 100.0).round();
    // Веснушки бывают у светлокожих, чаще у рыжих.
    let chance = if p.get(Slider::SkinTone) < 72.0 { 0.0 } else { p.ancestry[2] * (0.12 + p.get(Slider::HairRed) * 0.006) };
    let amount = if random.range(0.0, 1.0) < chance { random.range(12.0, 70.0) } else { 0.0 };
    p.set(Slider::Freckles, amount.round());
    let kinds = [4.0, 1.6, 1.4, 1.2, 0.8, 1.4];
    p.set(Slider::FreckleKind, value(choose(&kinds, random), kinds.len()));
    // Родинки есть почти у всех, обычно немного. С десятком на каждом лица выглядели неряшливо.
    let amount = if random.range(0.0, 1.0) < 0.80 { random.bell(9.0, 9.0).clamp(2.0, 60.0) } else { 0.0 };
    p.set(Slider::Moles, amount.round());
    let kinds = [5.0, 1.2, 0.8, 1.0, 1.2, 1.2];
    p.set(Slider::MoleKind, value(choose(&kinds, random), kinds.len()));
    p.set(Slider::MolePlace, any(random));
    // Витилиго: редко, чаще небольшое, сплошное совсем редко.
    let sick = random.range(0.0, 1.0) < VITILIGO_CHANCE;
    let share = if random.range(0.0, 1.0) < 0.08 { random.range(70.0, 100.0) } else { random.range(0.2, 1.0).powi(2) * 45.0 };
    p.set(Slider::Vitiligo, if sick { share.round().max(2.0) } else { 0.0 });
    let kinds = [5.0, 2.6, 1.0, 1.2, 0.8];
    p.set(Slider::VitiligoKind, value(choose(&kinds, random), kinds.len()));
    p.set(Slider::VitiligoPlace, any(random));
}

fn choose(weights: &[f32], random: &mut Random) -> usize {
    let mut dice = random.range(0.0, weights.iter().sum());
    weights.iter().position(|w| { dice -= w; dice <= 0.0 }).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_its_own_place_on_the_slider() {
        for count in [MOLE_KINDS.len(), FRECKLE_KINDS.len(), VITILIGO_KINDS.len()] {
            for k in 0..count {
                assert_eq!(kind(value(k, count), count), k);
            }
            assert_eq!((kind(0.0, count), kind(100.0, count)), (0, count - 1));
        }
        assert_eq!(freckle_places(&Person::default()), [1.0, 0.9, 0.20, 0.05, 0.0], "обычный вид первый");
    }

    #[test]
    fn babies_have_no_freckles_and_almost_no_moles() {
        let mut p = Person { age: 1.0, ..Default::default() };
        p.set(Slider::Freckles, 100.0);
        p.set(Slider::Moles, 100.0);
        assert!(freckles(&p) == 0.0 && moles(&p) < 4);
        p.age = 25.0;
        assert!(freckles(&p) == 1.0 && moles(&p) == MOST_MOLES);
    }

    #[test]
    fn vitiligo_is_rare_and_comes_in_every_size() {
        let mut random = Random::new(1);
        let all: Vec<Person> = (0..20_000).map(|_| random.settler([0.4, 0.3, 0.3])).collect();
        let sick: Vec<f32> = all.iter().map(|p| p.get(Slider::Vitiligo)).filter(|v| *v > 0.0).collect();
        let share = sick.len() as f32 / all.len() as f32;
        assert!((0.003..0.010).contains(&share), "витилиго у {:.2}%", share * 100.0);
        assert!(sick.iter().any(|v| *v > 70.0) && sick.iter().filter(|v| **v < 25.0).count() * 2 > sick.len());
        let with = |k: usize| all.iter().filter(|p| kind(p.get(Slider::MoleKind), MOLE_KINDS.len()) == k).count();
        assert!((0..MOLE_KINDS.len()).all(|k| with(k) > 800), "все рисунки родинок встречаются");
    }
}
