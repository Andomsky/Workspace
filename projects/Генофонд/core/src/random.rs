//! Случайные числа и случайный человек. Одинаковое зерно даёт одинаковый результат
//! на любом устройстве.

use crate::marks;
use crate::metabolism;
use crate::{albinism, barber, pelt, peoples, squint, training};
use crate::person::{DYES, Mole, Person, Sex};
use crate::place::SPOTS;
use crate::sliders::Slider;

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

    /// Случайный взрослый: стартовый житель одного из народов, каждый четвёртый метис.
    pub fn person(&mut self) -> Person {
        let main = (self.next() % 3) as usize;
        let mut ancestry = [0.0; 3];
        ancestry[main] = 1.0;
        if self.range(0.0, 1.0) < 0.25 {
            let other = (main + 1 + (self.next() % 2) as usize) % 3;
            ancestry[other] = self.range(0.2, 0.5);
            ancestry[main] = 1.0 - ancestry[other];
        }
        self.settler(ancestry)
    }

    /// Стартовый житель с такими предками.
    pub fn settler(&mut self, ancestry: [f32; 3]) -> Person {
        let sex = *self.pick(&[Sex::Female, Sex::Male]);
        let mut p = Person { sex, ancestry, age: self.bell(31.0, 11.0).clamp(18.0, 78.0).round(), ..Default::default() };
        peoples::dress(&mut p, self);
        self.colors(&mut p);
        marks::settle(&mut p, self);
        albinism::settle(&mut p, self);
        squint::settle(&mut p, self);
        pelt::settle(&mut p, self);
        // Родовые родинки на своих местах: у каждого четвёртого одна или две.
        if self.range(0.0, 1.0) < 0.25 {
            for _ in 0..1 + self.next() % 2 {
                let at = *self.pick(&SPOTS);
                p.moles.push(Mole { at: at.map(|v| v + self.range(-0.12, 0.12)), size: self.range(1.2, 2.4) });
            }
        }
        // Склонность к ожирению есть у каждого восьмого.
        let risk = if self.range(0.0, 1.0) < 0.12 { self.range(35.0, 100.0) } else { 0.0 };
        p.set(Slider::ObesityRisk, risk.round());
        self.live(&mut p);
        p
    }

    /// То, что даёт жизнь, а не гены: вес, мышцы и нагрузка, причёска, одежда.
    pub fn live(&mut self, p: &mut Person) {
        let (weight, muscle) = metabolism::usual(p, metabolism::Table::of_settler(self));
        p.weight = self.bell(weight, 5.0).clamp(3.0, 98.0).round();
        let work = training::settle(p, self);
        p.muscle = self.bell(muscle + work, 8.0).clamp(3.0, 98.0).round();
        barber::groom(p, self);
        // Туника любого цвета, штаны неяркие, сапоги кожаные.
        p.clothes = [&DYES[..], &DYES[5..], &DYES[6..9]].map(|dyes| *self.pick(dyes));
    }

    /// Стартовое население одного народа: `count` человек, среди которых нет двойников.
    /// Похожего на уже созданного просто бросаем заново.
    pub fn settlers(&mut self, count: usize, ancestry: [f32; 3]) -> Vec<Person> {
        let mut all: Vec<Person> = Vec::with_capacity(count);
        for _ in 0..count * 40 {
            if all.len() == count {
                break;
            }
            let new = self.settler(ancestry);
            if !all.iter().any(|old| old.is_double(&new)) {
                all.push(new);
            }
        }
        all
    }

    /// Средние цвета по долям внешности: кожа, пигменты волос и глаз. Здесь же завиток, облысение и осанка.
    fn colors(&mut self, p: &mut Person) {
        // Ползунок, середина и разброс у каждого народа. Светлые глаза и волосы почти только у европеоидов.
        let table = [
            (Slider::SkinTone, [19.0, 69.0, 82.0], [11.0, 9.0, 9.0]),
            (Slider::SkinWarmth, [52.0, 58.0, 44.0], [9.0, 9.0, 11.0]),
            (Slider::HairDark, [97.0, 96.0, 56.0], [4.0, 4.0, 21.0]),
            (Slider::HairRed, [6.0, 6.0, 20.0], [4.0, 4.0, 14.0]),
            (Slider::EyeDark, [97.0, 95.0, 42.0], [4.0, 5.0, 25.0]),
            (Slider::EyeGreen, [40.0, 40.0, 38.0], [20.0, 20.0, 26.0]),
            (Slider::HairCurl, [90.0, 8.0, 30.0], [7.0, 7.0, 15.0]),
            // Сверено с частотой облысения по десятилетиям жизни, см. KNOWLEDGE.md.
            (Slider::Balding, [30.0, 28.0, 55.0], [38.0, 42.0, 35.0]),
            (Slider::BaldingKind, [40.0; 3], [28.0; 3]),
            (Slider::Stoop, [50.0; 3], [28.0; 3]),
        ];
        for (slider, means, spreads) in table {
            let mix = |of: [f32; 3]| -> f32 { of.iter().zip(p.ancestry).map(|(m, a)| m * a).sum() };
            p.set(slider, self.bell(mix(means), mix(spreads)).round());
        }
        // Настоящий рыжий встречается редко, но встречается.
        if p.ancestry[2] > 0.6 && self.range(0.0, 1.0) < 0.05 {
            p.set(Slider::HairRed, self.range(75.0, 98.0).round());
            p.set(Slider::HairDark, self.range(25.0, 50.0).round());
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

    /// Самый тяжёлый случай: все 5000 из одного народа и потому похожи друг на друга сильнее всего.
    #[test]
    fn each_people_has_five_thousand_without_doubles() {
        std::thread::scope(|scope| {
            for people in &peoples::PEOPLES {
                scope.spawn(move || {
                    let ancestry = std::array::from_fn(|i| (i == people.index) as u8 as f32);
                    assert_eq!(Random::new(7).settlers(5000, ancestry).len(), 5000, "{}: не хватило непохожих", people.name);
                });
            }
        });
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
