//! Деревня: что станет с народом через поколения. Пары складываются случайно, но не между близкой роднёй, у кого сколько детей тоже
//! решает случай, а всего людей остаётся столько же. Ничего, кроме этого, на черты не давит: так видно, что делают сами гены.

use crate::genome::Genome;
use crate::luck;
use crate::person::{Person, Sex};
use crate::random::Random;
use crate::stats::{self, Summary};

struct Villager {
    look: Person,
    genes: Genome,
    luck: i32,
    /// Номера матери и отца в прошлом поколении и их удача. У стартовых жителей родителей нет.
    parents: Option<[usize; 2]>,
    elders: [i32; 2],
}

pub struct Village {
    people: Vec<Villager>,
    /// Сводка каждого поколения. Первая: стартовые жители.
    pub history: Vec<Summary>,
}

impl Village {
    /// Новая деревня из стартовых жителей с такими предками.
    pub fn settle(count: usize, ancestry: [f32; 3], random: &mut Random) -> Village {
        let people: Vec<Villager> = (0..count).map(|i| {
            let look = random.settler(ancestry);
            Villager { genes: Genome::behind(&look, i as u32, random), look, luck: luck::at_birth(random), parents: None, elders: [luck::USUAL; 2] }
        }).collect();
        let first = stats::of(people.iter().map(|v| &v.look));
        Village { people, history: vec![first] }
    }

    pub fn people(&self) -> impl Iterator<Item = &Person> {
        self.people.iter().map(|v| &v.look)
    }

    /// Следующее поколение: прежнее уходит, на его месте столько же детей.
    pub fn next(&mut self, random: &mut Random) {
        let couples = self.couples(random);
        if couples.is_empty() {
            return;
        }
        let born = (0..self.people.len()).map(|_| {
            let [m, f] = *random.pick(&couples);
            let (mother, father) = (&self.people[m], &self.people[f]);
            let genes = Genome::child(&mother.genes, mother.elders, &father.genes, father.elders, random);
            let sex = *random.pick(&[Sex::Female, Sex::Male]);
            Villager { look: genes.grow(sex, 30.0, random), genes, luck: luck::at_birth(random), parents: Some([m, f]), elders: [mother.luck, father.luck] }
        }).collect();
        self.people = born;
        self.history.push(stats::of(self.people.iter().map(|v| &v.look)));
    }

    /// Пары: каждый с одним. Родным братьям и сёстрам, в том числе сводным, ищем другую пару.
    fn couples(&self, random: &mut Random) -> Vec<[usize; 2]> {
        let mut by = |sex: Sex| -> Vec<usize> {
            let mut all: Vec<usize> = (0..self.people.len()).filter(|i| self.people[*i].look.sex == sex).collect();
            for i in (1..all.len()).rev() {
                all.swap(i, (random.next() % (i as u64 + 1)) as usize);
            }
            all
        };
        let (women, mut men) = (by(Sex::Female), by(Sex::Male));
        let kin = |a: usize, b: usize| match (self.people[a].parents, self.people[b].parents) {
            (Some(x), Some(y)) => x[0] == y[0] || x[1] == y[1],
            _ => false,
        };
        let count = women.len().min(men.len());
        for i in 0..count {
            if let Some(other) = (0..men.len()).map(|k| (i + k) % men.len()).find(|k| !kin(women[i], men[*k]) && (*k >= i || !kin(women[*k], men[i]))) {
                men.swap(i, other);
            }
        }
        (0..count).map(|i| [women[i], men[i]]).filter(|[a, b]| !kin(*a, *b)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sliders::Slider;

    #[test]
    fn a_village_keeps_its_size_and_marries_no_siblings() {
        let mut random = Random::new(2);
        let mut village = Village::settle(60, [0.0, 0.0, 1.0], &mut random);
        for generation in 1..=12 {
            let couples = village.couples(&mut random);
            assert!(couples.len() > 15, "пар {}", couples.len());
            for [a, b] in &couples {
                let (x, y) = (village.people[*a].parents, village.people[*b].parents);
                assert!(x.is_none() || x.zip(y).is_some_and(|(x, y)| x[0] != y[0] && x[1] != y[1]));
            }
            let mut once: Vec<usize> = couples.iter().flatten().copied().collect();
            once.sort();
            once.dedup();
            assert_eq!(once.len(), couples.len() * 2, "у каждого одна пара");
            village.next(&mut random);
            assert_eq!((village.people.len(), village.history.len()), (60, generation + 1));
        }
    }

    /// Чем меньше деревня, тем дальше её уводит случай: в одной через 25 поколений почти все светлоглазые, в соседней ни одного. Лица при
    /// этом остаются разными, их обновляет личная мутация.
    #[test]
    fn chance_leads_small_villages_far_apart() {
        let light_eyed = |count: usize, seed: u64| {
            let mut random = Random::new(seed);
            let mut village = Village::settle(count, [0.0, 0.0, 1.0], &mut random);
            (0..25).for_each(|_| village.next(&mut random));
            village.people().filter(|p| p.get(Slider::EyeDark) < 35.0).count() as f32 / count as f32
        };
        let apart = |count: usize, villages: u64| {
            let shares: Vec<f32> = (1..=villages).map(|seed| light_eyed(count, seed)).collect();
            let mean = shares.iter().sum::<f32>() / shares.len() as f32;
            (shares.iter().map(|s| (s - mean).powi(2)).sum::<f32>() / shares.len() as f32).sqrt()
        };
        let (small, large) = (apart(24, 16), apart(400, 4));
        assert!(small > 0.18 && large < 0.14 && small > 1.6 * large, "доля светлоглазых расходится на {small:.2} в деревнях из 24 человек и на {large:.2} из 400");
    }
}
