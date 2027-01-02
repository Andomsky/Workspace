//! Деревня: что станет с народом через поколения. Пару человек выбирает из нескольких встречных: чуть охотнее того, кто похож на него
//! самого или на его родителя другого пола, и никогда близкую родню. У кого сколько детей, решает случай, а всего людей остаётся
//! столько же. Ничего, кроме этого, на черты не давит: так видно, что делают сами гены.

use crate::genome::{self, ECHO, Echo, Genome};
use crate::lineage::{self, Elder, Kinds, Lineage};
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
    /// Какие виды черт были в его роду.
    line: Lineage,
}

pub struct Village {
    people: Vec<Villager>,
    /// Прошлые поколения, последнее в конце: родители нынешних жителей, дальше их деды. Родословную здесь уже не держим.
    past: Vec<Vec<Villager>>,
    /// Стартовые жители: виды их черт и гены. От них пошли все копии, и древний ген берут тоже у них.
    founders: Vec<(Kinds, Genome)>,
    /// Сводка каждого поколения. Первая: стартовые жители.
    pub history: Vec<Summary>,
}

/// Из скольких встречных человек выбирает пару и насколько его вкус непредсказуем. Подобрано так, чтобы супруги были похожи не сильнее
/// живых: рост у них связан на 0,23 (Стулп и др., 2017, 43 страны), остальное слабее.
pub const MEET: usize = 6;
pub const WHIM: f32 = 0.30;
/// Сколько прошлых поколений помнить. Предок из более далёкого отдаёт что-то сам реже раза на тысячу, а это уже дно, `genome::ECHO`.
const DEEP: usize = 4;

impl Village {
    /// Новая деревня из стартовых жителей с такими предками.
    pub fn settle(count: usize, ancestry: [f32; 3], random: &mut Random) -> Village {
        let mut founders = vec![];
        let people: Vec<Villager> = (0..count).map(|i| {
            let look = random.settler(ancestry);
            let (genes, kinds) = (Genome::behind(&look, i as u32, random), lineage::kinds(&look));
            let line = Lineage::founder(i as u32, &kinds);
            founders.push((kinds, genes.clone()));
            Villager { genes, look, luck: luck::at_birth(random), parents: None, elders: [luck::USUAL; 2], line }
        }).collect();
        let first = stats::of(people.iter().map(|v| &v.look));
        Village { people, past: vec![], founders, history: vec![first] }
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
        // Что было в роду каждой пары, а копий уже нет.
        let lost: Vec<(Lineage, Vec<Elder<u32>>)> = couples.iter().map(|[m, f]| {
            let [m, f] = [&self.people[*m], &self.people[*f]];
            (Lineage::child(&m.line, &f.line), Lineage::lost([(&m.line, &m.genes), (&f.line, &f.genes)], |who| self.founders.get(who as usize).map(|f| &f.0)))
        }).collect();
        let born = (0..self.people.len()).map(|_| {
            let pair = (random.next() % couples.len() as u64) as usize;
            let ([m, f], (line, lost)) = (couples[pair], &lost[pair]);
            let (mother, father) = (&self.people[m], &self.people[f]);
            let elders = lineage::elders([(0, m), (0, f)], |(ago, i)| self.who(ago, i).parents.filter(|_| ago < self.past.len()).map(|p| p.map(|i| (ago + 1, i))), random);
            let mut pieces: Vec<Echo> = elders.iter().map(|e| Echo { part: e.part, genes: &self.who(e.who.0, e.who.1).genes, back: e.back, side: e.side }).collect();
            pieces.extend(lost.iter().filter(|_| random.range(0.0, 1.0) < ECHO).map(|e| Echo { part: e.part, genes: &self.founders[e.who as usize].1, back: e.back, side: e.side }));
            let genes = Genome::child_with(&mother.genes, mother.elders, &father.genes, father.elders, &pieces, random, |_| {});
            let sex = *random.pick(&[Sex::Female, Sex::Male]);
            Villager { look: genes.grow(sex, 30.0, random), genes, luck: luck::at_birth(random), parents: Some([m, f]), elders: [mother.luck, father.luck], line: line.clone() }
        }).collect();
        let mut gone = std::mem::replace(&mut self.people, born);
        gone.iter_mut().for_each(|v| v.line = Lineage::default());
        self.past.push(gone);
        if self.past.len() > DEEP {
            self.past.remove(0);
        }
        self.history.push(stats::of(self.people.iter().map(|v| &v.look)));
    }

    /// Житель столько поколений назад. Ноль: нынешнее поколение.
    fn who(&self, ago: usize, i: usize) -> &Villager {
        if ago == 0 { &self.people[i] } else { &self.past[self.past.len() - ago][i] }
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
        let mut pairs = vec![];
        for her in women {
            // Встретились те, кто ещё свободен. Решают оба: чем меньше каждый расходится со своим вкусом, тем охотнее.
            let met: Vec<usize> = (0..men.len()).filter(|k| !kin(her, men[*k])).take(MEET).collect();
            let hers = self.taste(her, random);
            let choice = met.into_iter().map(|k| (k, genome::unlike(hers, &self.people[men[k]].look) + genome::unlike(self.taste(men[k], random), &self.people[her].look) + random.bell(0.0, WHIM)))
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((k, _)) = choice {
                pairs.push([her, men.swap_remove(k)]);
            }
        }
        pairs
    }

    /// На кого должен быть похож тот, кто нравится: на самого человека или на его родителя другого пола (просьба владельца, 02.01.2027).
    fn taste(&self, who: usize, random: &mut Random) -> &Person {
        let me = &self.people[who];
        match me.parents {
            Some(parents) if random.next() % 2 == 0 => &self.who(1, parents[(me.look.sex == Sex::Female) as usize]).look,
            _ => &me.look,
        }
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

    /// Супруги похожи, но слабо: рост связан примерно на 0,23, как у живых.
    #[test]
    fn spouses_are_a_little_alike() {
        let (mut random, mut pairs) = (Random::new(4), vec![]);
        for _ in 0..3 {
            let mut village = Village::settle(400, [0.0, 0.0, 1.0], &mut random);
            (0..3).for_each(|_| village.next(&mut random));
            pairs.extend(village.couples(&mut random).into_iter().map(|[a, b]| [a, b].map(|i| village.people[i].look.clone())));
        }
        let tied = |s: Slider| {
            let side = |k: usize| -> Vec<f32> { let v: Vec<f32> = pairs.iter().map(|p| p[k].get(s)).collect(); let mean = v.iter().sum::<f32>() / v.len() as f32; v.iter().map(|x| x - mean).collect() };
            let (a, b) = (side(0), side(1));
            let dot = |x: &[f32], y: &[f32]| x.iter().zip(y).map(|(x, y)| x * y).sum::<f32>();
            dot(&a, &b) / (dot(&a, &a) * dot(&b, &b)).sqrt()
        };
        let all: Vec<(Slider, f32)> = [Slider::Height, Slider::SkinTone, Slider::HairDark, Slider::EyeDark, Slider::NoseLength, Slider::FaceLength, Slider::EyeSize, Slider::MouthWidth].map(|s| (s, tied(s))).to_vec();
        let mean = all.iter().map(|x| x.1).sum::<f32>() / all.len() as f32;
        println!("{} пар, связь {all:?}, в среднем {mean:.2}", pairs.len());
        assert!((0.10..0.35).contains(&all[0].1), "рост супругов связан на {:.2}", all[0].1);
        assert!((0.05..0.28).contains(&mean), "черты супругов связаны на {mean:.2}");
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
        // Пары складываются по схожести, поэтому и большая деревня гуляет чуть шире, чем при парах наугад.
        let (small, large) = (apart(24, 20), apart(400, 5));
        assert!(small > 0.22 && large < 0.20 && small > 1.6 * large, "доля светлоглазых расходится на {small:.2} в деревнях из 24 человек и на {large:.2} из 400");
    }
}
