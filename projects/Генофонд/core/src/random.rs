//! Случайные числа и случайный человек. Одинаковое зерно даёт одинаковый результат
//! на любом устройстве.

use crate::metabolism;
use crate::person::{BEARDS, DYES, HAIRSTYLES, Mole, Person, Sex};
use crate::place::SPOTS;
use crate::sliders::{Group, Role, Slider};

pub struct Random(u64);

impl Random {
    pub fn new(seed: u64) -> Self {
        Random(seed ^ 0x9E37_79B9_7F4A_7C15)
    }

    /// SplitMix64.
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Равномерно от a до b.
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * ((self.next() >> 40) as f32 / (1u64 << 24) as f32)
    }

    /// Колоколом вокруг mean: середина чаще, края реже.
    pub fn bell(&mut self, mean: f32, spread: f32) -> f32 {
        let sum: f32 = (0..6).map(|_| self.range(-1.0, 1.0)).sum();
        mean + spread * sum / 2f32.sqrt()
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[(self.next() % items.len() as u64) as usize]
    }

    /// Случайный взрослый. Цвета согласованы с типом внешности.
    pub fn person(&mut self) -> Person {
        let sex = *self.pick(&[Sex::Female, Sex::Male]);
        let mut p = Person { sex, age: self.range(18.0, 62.0).round(), ..Default::default() };
        let main = (self.next() % 3) as usize;
        p.ancestry = [0.0; 3];
        p.ancestry[main] = 1.0;
        if self.range(0.0, 1.0) < 0.25 {
            let other = (main + 1 + (self.next() % 2) as usize) % 3;
            let share = self.range(0.2, 0.5);
            p.ancestry[other] = share;
            p.ancestry[main] = 1.0 - share;
        }
        for s in Slider::ALL {
            let info = s.info();
            let spread = match (info.role, info.group) {
                _ if matches!(s, Slider::AsymSag | Slider::SkinAging | Slider::AgeSag | Slider::AgeDroop | Slider::AgeWrinkle) => 24.0,
                (Role::Main, _) => 26.0,
                (_, Group::Asymmetry) => 9.0,
                (_, Group::Fat) => 17.0,
                (Role::Color, _) => 14.0,
                _ => 13.0,
            };
            p.set(s, self.bell(info.default, spread).round());
        }
        self.colors(&mut p);
        // Склонность к ожирению есть у каждого восьмого. Вес складывается из обмена веществ и жизни.
        let risk = if self.range(0.0, 1.0) < 0.12 { self.range(35.0, 100.0) } else { 0.0 };
        p.set(Slider::ObesityRisk, risk.round());
        let (weight, muscle) = metabolism::usual(&p);
        p.weight = self.bell(weight, 9.0).clamp(3.0, 98.0).round();
        p.muscle = self.bell(muscle, 8.0).clamp(3.0, 98.0).round();
        // Веснушки и родинки есть не у всех.
        let light = p.get(Slider::SkinTone) > 60.0;
        let freckles = if light && self.range(0.0, 1.0) < 0.3 { self.range(20.0, 95.0) } else { self.range(0.0, 8.0) };
        p.set(Slider::Freckles, freckles.round());
        let moles = if self.range(0.0, 1.0) < 0.45 { self.range(20.0, 90.0) } else { 0.0 };
        p.set(Slider::Moles, moles.round());
        // Родовые родинки на своих местах: у половины людей от одной до трёх.
        if self.range(0.0, 1.0) < 0.5 {
            for _ in 0..1 + self.next() % 3 {
                let at = self.pick(&SPOTS).map(|v| v);
                p.moles.push(Mole { at: at.map(|v| v + self.range(-0.12, 0.12)), size: self.range(1.6, 3.6) });
            }
        }
        p.hairstyle = self.pick(&HAIRSTYLES[1..]).0.into();
        if sex == Sex::Male && self.range(0.0, 1.0) < 0.55 {
            p.beard = self.pick(&BEARDS[1..]).0.into();
        }
        // Туника любого цвета, штаны неяркие, сапоги кожаные.
        p.clothes = [&DYES[..], &DYES[5..], &DYES[6..9]].map(|dyes| *self.pick(dyes));
        p
    }

    /// Средние цвета по долям внешности: кожа, пигменты волос и глаз, завиток.
    fn colors(&mut self, p: &mut Person) {
        let table = [
            (Slider::SkinTone, [17.0, 70.0, 82.0], 7.0),
            (Slider::HairDark, [97.0, 95.0, 56.0], 14.0),
            (Slider::HairRed, [8.0, 8.0, 24.0], 14.0),
            (Slider::EyeDark, [95.0, 92.0, 46.0], 18.0),
            (Slider::EyeGreen, [40.0, 40.0, 38.0], 26.0),
            (Slider::HairCurl, [90.0, 8.0, 32.0], 14.0),
        ];
        for (slider, means, spread) in table {
            let mean: f32 = means.iter().zip(p.ancestry).map(|(m, a)| m * a).sum();
            p.set(slider, self.bell(mean, spread).round());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_person() {
        assert_eq!(Random::new(3).person(), Random::new(3).person());
        assert_ne!(Random::new(3).person(), Random::new(4).person());
    }

    #[test]
    fn random_people_are_almost_never_doubles() {
        let mut random = Random::new(1);
        let people: Vec<_> = (0..400).map(|_| random.person()).collect();
        let doubles = (0..400).flat_map(|i| (0..i).map(move |j| (i, j))).filter(|&(i, j)| people[i].is_double(&people[j])).count();
        assert_eq!(doubles, 0, "из 79 800 пар");
    }

    #[test]
    fn bell_is_centred() {
        let mut r = Random::new(5);
        let v: Vec<f32> = (0..20_000).map(|_| r.bell(50.0, 20.0)).collect();
        let mean = v.iter().sum::<f32>() / v.len() as f32;
        let sd = (v.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / v.len() as f32).sqrt();
        assert!((mean - 50.0).abs() < 0.6 && (sd - 20.0).abs() < 0.6, "{mean} {sd}");
    }
}
