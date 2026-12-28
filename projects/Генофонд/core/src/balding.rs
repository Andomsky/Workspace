//! Облысение: зависит от генов, возраста и пола. Любая причёска с годами может поредеть,
//! отдельной причёски «лысина» нет. Источники и сверка с частотами в KNOWLEDGE.md.

use crate::person::{Person, Sex};
use crate::sliders::Slider;

/// Насколько далеко зашло: 0 все волосы на месте, 1 остался один венчик.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Balding {
    /// Линия волос отступает ото лба и висков.
    pub front: f32,
    /// Пятно на макушке.
    pub crown: f32,
    /// Волосы на темени редеют, но не выпадают совсем. У женщин бывает только так.
    pub thin: f32,
}

/// За сколько лет от первых залысин остаётся один венчик.
const YEARS: f32 = 35.0;

/// В каком возрасте человек начнёт лысеть.
pub fn onset(p: &Person) -> f32 {
    95.0 - 0.8 * p.get(Slider::Balding) + if p.sex == Sex::Female { 12.0 } else { 0.0 }
}

impl Balding {
    pub fn of(p: &Person) -> Balding {
        if p.get(Slider::Balding) < 0.5 {
            return Balding::default();
        }
        let k = ((p.age - onset(p)) / YEARS).clamp(0.0, 1.0);
        if p.sex == Sex::Female {
            return Balding { thin: 0.6 * k, ..Balding::default() };
        }
        // Одни лысеют со лба, другие с макушки. К концу всё сходится.
        let lead = k.powf(0.8);
        let late = ((k - 0.35) / 0.65).max(0.0);
        let kind = p.get(Slider::BaldingKind) / 100.0;
        Balding { front: lead + (late - lead) * kind, crown: late + (lead - late) * kind, thin: 0.35 * k }
    }

    /// Округлённо: движок пересобирает причёску, только когда разница уже видна.
    pub fn rounded(self) -> Balding {
        let near = |v: f32| (v * 40.0).round() / 40.0;
        Balding { front: near(self.front), crown: near(self.crown), thin: near(self.thin) }
    }

    /// Одним числом: насколько лысина бросается в глаза.
    pub fn bare(&self) -> f32 {
        self.front.max(self.crown).max(self.thin * 0.5)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn man(age: f32, gene: f32, kind: f32) -> Person {
        let mut p = Person { sex: Sex::Male, age, ..Default::default() };
        p.set(Slider::Balding, gene);
        p.set(Slider::BaldingKind, kind);
        p
    }

    #[test]
    fn hair_never_grows_back_and_genes_decide_when_it_falls() {
        for gene in [30.0, 60.0, 100.0] {
            let path: Vec<f32> = (18..=100).map(|age| Balding::of(&man(age as f32, gene, 30.0)).bare()).collect();
            assert!(path.windows(2).all(|w| w[1] >= w[0]));
        }
        assert_eq!(Balding::of(&man(100.0, 0.0, 50.0)), Balding::default(), "без склонности не лысеют и в сто лет");
        assert!(Balding::of(&man(30.0, 100.0, 0.0)).front > 0.3 && Balding::of(&man(30.0, 50.0, 0.0)).front == 0.0);
        let (brow, crown) = (Balding::of(&man(50.0, 80.0, 0.0)), Balding::of(&man(50.0, 80.0, 100.0)));
        assert!(brow.front > brow.crown && crown.crown > crown.front);
    }

    #[test]
    fn women_do_not_lose_the_hairline() {
        let mut p = man(80.0, 100.0, 0.0);
        p.sex = Sex::Female;
        let b = Balding::of(&p);
        assert!(b.front == 0.0 && b.crown == 0.0 && b.thin > 0.5);
    }
}
