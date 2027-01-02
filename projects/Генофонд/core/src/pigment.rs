//! Пигмент: четыре настоящих гена, которые красят сразу кожу, волосы, глаза и веснушки. Поэтому светлые волосы чаще ходят вместе с голубыми
//! глазами, а рыжие с веснушками и бледной кожей: особого правила для этого нет, гены одни и те же.
//!
//! Частоты копий у народов измерены (1000 Genomes и статьи), сила подобрана по долям из KNOWLEDGE.md. Остальной цвет дают сотни мелких
//! генов, их считает `genome` как обычную черту.

use crate::person::Person;
use crate::random::Random;
use crate::sliders::Slider;

pub const GENES: usize = 4;
/// HERC2: 1 это светлые глаза. SLC24A5 и SLC45A2: 1 это светлая кожа. MC1R: 1 слабая копия, 2 рыжая.
const HERC2: usize = 0;
const SLC24A5: usize = 1;
const SLC45A2: usize = 2;
const MC1R: usize = 3;

/// Доля копии 1 у негроидов, монголоидов и европеоидов.
const LIGHT: [[f32; 3]; 3] = [[0.03, 0.01, 0.64], [0.03, 0.01, 0.99], [0.03, 0.01, 0.94]];
/// Доли слабой и рыжей копии MC1R. Под сильным солнцем отбор их убирает.
const WEAK: [f32; 3] = [0.0, 0.0, 0.18];
const RED: [f32; 3] = [0.0, 0.0, 0.20];

/// Ползунки, которые красят эти гены.
pub const COLORS: [Slider; 4] = [Slider::SkinTone, Slider::HairDark, Slider::HairRed, Slider::EyeDark];

/// Копии от матери и от отца у каждого гена.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pigment(pub [[u8; 2]; GENES]);

impl Pigment {
    pub fn random(ancestry: [f32; 3], random: &mut Random) -> Pigment {
        let copy = |gene: usize, random: &mut Random| -> u8 {
            // Каждая копия пришла от одного из народов человека.
            let mut dice = random.range(0.0, 1.0);
            let k = (0..3).find(|k| { dice -= ancestry[*k]; dice <= 0.0 }).unwrap_or(2);
            let roll = random.range(0.0, 1.0);
            if gene == MC1R { if roll < RED[k] { 2 } else if roll < RED[k] + WEAK[k] { 1 } else { 0 } } else { (roll < LIGHT[gene][k]) as u8 }
        };
        Pigment(std::array::from_fn(|gene| [copy(gene, random), copy(gene, random)]))
    }

    fn light(&self, gene: usize) -> f32 {
        self.0[gene].iter().map(|c| (*c == 1) as u8 as f32).sum()
    }

    fn red(&self) -> (f32, f32) {
        let count = |kind: u8| self.0[MC1R].iter().filter(|c| **c == kind).count() as f32;
        (count(2), count(1))
    }

    /// Рыжие ли волосы: нужны две рыжие копии, а рыжая со слабой дают каштановые с рыжиной.
    pub fn is_red(&self) -> bool {
        self.0[MC1R] == [2, 2]
    }

    /// Сколько светлых копий HERC2 (светлые глаза) и рыжих MC1R.
    pub fn hidden(&self) -> [u8; 2] {
        [self.light(HERC2) as u8, self.red().0 as u8]
    }

    /// Сколько эти гены добавляют к тону кожи, тёмному и рыжему пигменту волос и тёмному пигменту глаз.
    pub fn color(&self) -> [f32; 4] {
        let (herc2, skin1, skin2, (red, weak)) = (self.light(HERC2), self.light(SLC24A5), self.light(SLC45A2), self.red());
        let ginger = match (red as u8, weak as u8) { (2, _) => 66.0, (1, 1) => 24.0, (1, _) => 7.0, (_, 2) => 6.0, (_, 1) => 2.0, _ => 0.0 };
        [
            9.0 * skin1 + 6.5 * skin2 + 1.0 * herc2 + 2.5 * red + 0.8 * weak,
            -8.0 * skin2 - 8.0 * herc2 - 3.0 * red - if red == 2.0 { 10.0 } else { 0.0 },
            ginger,
            [0.0, -30.0, -68.0][herc2 as usize] - 3.0 * skin2,
        ]
    }

    /// Насколько ближе порог веснушек, в обычных отклонениях.
    pub fn freckles(&self) -> f32 {
        let (red, weak) = self.red();
        1.1 * red + 0.45 * weak
    }

    /// Гены, которые могли дать такие цвета. Перебираем возможных людей этого народа и берём того, чьи цвета ближе: так находятся и
    /// скрытые копии. `usual`: среднее и разброс остального цвета, который даёт фон из мелких генов.
    pub fn behind(p: &Person, usual: impl Fn(Slider) -> (f32, f32), random: &mut Random) -> Pigment {
        let usual = COLORS.map(usual);
        let tries: Vec<(Pigment, f32)> = (0..400).map(|_| {
            let genes = Pigment::random(p.ancestry, random);
            let miss: f32 = genes.color().iter().zip(COLORS).zip(usual).map(|((c, s), (mean, spread))| ((p.get(s) - c - mean) / spread.max(1.0)).powi(2)).sum();
            (genes, miss)
        }).collect();
        let best = tries.iter().map(|t| t.1).fold(f32::MAX, f32::min);
        let weights: Vec<f32> = tries.iter().map(|t| (-(t.1 - best) / 2.0).exp()).collect();
        let mut dice = random.range(0.0, weights.iter().sum());
        tries.iter().zip(&weights).find(|(_, w)| { dice -= **w; dice <= 0.0 }).unwrap_or((&tries[0], &0.0)).0.0
    }
}
