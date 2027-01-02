//! Альбинизм: кожа, волосы и глаза почти или совсем без меланина. Числа и источники: KNOWLEDGE.md, «Альбинизм и
//! косоглазие».
//!
//! Это рецессивный признак: ребёнок родится альбиносом, только если получит сломанную копию одного и того же гена от обоих
//! родителей, а сами они могут быть обычными. У двух альбиносов с разными поломками дети обычные.

use crate::marks;
use crate::person::Person;
use crate::random::Random;
use crate::sliders::Slider;

/// Белый: меланина нет совсем (OCA1). Золотистый: чуть есть, волосы соломенные (OCA2, самый частый в Африке).
/// Рыжий: кожа красновато-бронзовая, волосы медные (OCA3).
pub const KINDS: [&str; 3] = ["Белый", "Золотистый", "Рыжий"];

/// Как часто встречается у каждого народа: в Африке один на 4000, у остальных один на 15–18 тысяч. Для игры взято вчетверо
/// чаще, иначе в городе на 5000 жителей не нашлось бы ни одного.
const CHANCE: [f32; 3] = [1.0 / 1000.0, 1.0 / 4000.0, 1.0 / 4000.0];
/// Виды у каждого народа: белый в Африке почти не встречается, рыжий только там.
const USUAL: [[f32; 3]; 3] = [[0.02, 0.68, 0.30], [0.65, 0.35, 0.0], [0.60, 0.40, 0.0]];
/// Из-за устройства глаза у альбиносов часто косоглазие.
pub const SQUINT: f32 = 0.45;

pub fn kind(p: &Person) -> usize {
    marks::kind(p.get(Slider::AlbinismKind), KINDS.len())
}

/// Насколько человек альбинос: 0 нет, 1 полностью.
pub fn amount(p: &Person) -> f32 {
    p.get(Slider::Albinism) / 100.0
}

/// Что ещё, кроме цвета кожи и волос, бывает у альбиноса. Меланин нужен и глазу: без него не вырастает самое зоркое место сетчатки, а радужка
/// пропускает свет (Grønskov и др., 2007; Neveu и др., 2022). По видам: белый, золотистый, рыжий. У рыжего зрение почти обычное.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Signs {
    /// Насколько радужка просвечивает красным: у белого она «от голубой до почти розовой и совсем прозрачная», у остальных отлив слабый.
    pub red_eyes: f32,
    /// Глаза мелко дрожат из стороны в сторону, сами по себе: размах в радианах. У малышей сильнее, с годами слабеет.
    pub tremor: f32,
    /// На сколько прикрыты веки: свет режет глаза.
    pub dazzled: f32,
    /// Насколько родинки бледно-розовые, а не коричневые: краски в них нет.
    pub pale_moles: f32,
    /// Насколько сквозь тонкую светлую кожу виднее кровь: розовеют нос, уши, веки и костяшки.
    pub rosy: f32,
}

impl Signs {
    pub fn of(p: &Person) -> Signs {
        let full = ((amount(p) - 0.4) / 0.6).clamp(0.0, 1.0);
        let of = |kinds: [f32; 3]| kinds[kind(p)] * full;
        let small = (1.0 - p.age / 12.0).clamp(0.0, 1.0);
        Signs {
            red_eyes: of([1.0, 0.38, 0.10]),
            tremor: of([0.062, 0.048, 0.0]) * (1.0 + 0.5 * small),
            dazzled: of([0.20, 0.14, 0.02]),
            pale_moles: of([1.0, 0.35, 0.0]),
            rosy: of([1.0, 0.5, 0.1]),
        }
    }
}

/// Какие копии генов меланина сломаны у этого человека: у альбиноса обе копии своего гена, у обычного бывает одна, и он об этом не знает.
/// Носителей много: при одном больном на 4000 это каждый тридцатый.
pub fn genes_behind(p: &Person, random: &mut Random) -> [[bool; 2]; 3] {
    let sick = (amount(p) > 0.5).then(|| kind(p));
    std::array::from_fn(|k| {
        if sick == Some(k) {
            return [true; 2];
        }
        // Больны те, у кого сломаны обе копии, поэтому доля сломанных копий это корень из доли больных.
        let copy = |random: &mut Random| {
            let mut dice = random.range(0.0, 1.0);
            let people = (0..3).find(|i| { dice -= p.ancestry[*i]; dice <= 0.0 }).unwrap_or(2);
            random.range(0.0, 1.0) < (CHANCE[people] * USUAL[people][k]).sqrt()
        };
        let pair = [copy(random), copy(random)];
        if pair == [true; 2] { [true, false] } else { pair }
    })
}

/// Вид альбинизма, если обе копии одного гена сломаны.
pub fn shown(broken: &[[bool; 2]; 3]) -> Option<usize> {
    broken.iter().position(|pair| *pair == [true; 2])
}

/// Ставит человеку альбинизм, который дали гены.
pub fn show(p: &mut Person, kind: Option<usize>, random: &mut Random) {
    p.set(Slider::Albinism, if kind.is_some() { random.range(85.0, 100.0).round() } else { 0.0 });
    if let Some(k) = kind {
        p.set(Slider::AlbinismKind, marks::value(k, KINDS.len()));
    }
}

/// Решает, альбинос ли стартовый житель.
pub fn settle(p: &mut Person, random: &mut Random) {
    let chance: f32 = CHANCE.iter().zip(p.ancestry).map(|(c, a)| c * a).sum();
    let sick = random.range(0.0, 1.0) < chance;
    p.set(Slider::Albinism, if sick { random.range(85.0, 100.0).round() } else { 0.0 });
    let weights: [f32; 3] = std::array::from_fn(|k| USUAL.iter().zip(p.ancestry).map(|(u, a)| u[k] * a).sum());
    let mut dice = random.range(0.0, weights.iter().sum());
    let k = weights.iter().position(|w| { dice -= w; dice <= 0.0 }).unwrap_or(1);
    p.set(Slider::AlbinismKind, marks::value(k, KINDS.len()));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Владелец, 02.01.2027: «Альбиносам добавь красные глаза, в целом и другие признаки альбиноса, кроме кожи и волос».
    #[test]
    fn albinos_have_more_than_pale_skin_and_hair() {
        let signs = |kind: usize, much: f32| {
            let mut p = Person { age: 30.0, ..Default::default() };
            p.set(Slider::Albinism, much);
            p.set(Slider::AlbinismKind, marks::value(kind, KINDS.len()));
            Signs::of(&p)
        };
        assert_eq!(signs(0, 0.0), Signs::default(), "у обычного человека признаков нет");
        let [white, golden, rufous] = [0, 1, 2].map(|k| signs(k, 100.0));
        assert!(white.red_eyes > 0.9 && white.red_eyes > 2.0 * golden.red_eyes && golden.red_eyes > 2.0 * rufous.red_eyes, "красные глаза у белого");
        assert!(white.tremor > golden.tremor && golden.tremor > 0.0 && rufous.tremor == 0.0, "дрожат глаза у первых двух");
        assert!(white.dazzled > golden.dazzled && white.dazzled < 0.3, "щурится, но глаза открыты");
    }

    #[test]
    fn albinos_are_rare_and_look_their_own_way_in_every_people() {
        let mut random = Random::new(9);
        for (people, usual) in [(0, 1), (2, 0)] {
            let ancestry = std::array::from_fn(|i| (i == people) as u8 as f32);
            let mut all: Vec<Person> = (0..300_000).map(|_| { let mut p = Person { ancestry, ..Default::default() }; settle(&mut p, &mut random); p }).collect();
            let total = all.len() as f32;
            all.retain(|p| amount(p) > 0.0);
            let share = all.len() as f32 / total;
            assert!((0.6..1.5).contains(&(share / CHANCE[people])), "народ {people}: {share}");
            let counts: [usize; 3] = std::array::from_fn(|k| all.iter().filter(|p| kind(p) == k).count());
            assert!((0..3).all(|k| counts[k] <= counts[usual]), "народ {people}: {counts:?}");
        }
    }
}
