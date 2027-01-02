//! Семья: кто чей ребёнок и как рождаются дети.

use crate::code;
use crate::genome::Genome;
use crate::luck;
use crate::person::{ADULT, MAX_MOLES, Mole, Person, Sex};
use crate::place::SPOTS;
use crate::random::Random;
use serde::{Deserialize, Serialize};

/// Человек со своими генами и роднёй. Предков храним и после смерти: по ним видно, откуда черта.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Relative {
    pub person: Person,
    pub genes: Genome,
    /// Удача от 0 до 20, случайная при рождении.
    pub luck: i32,
    /// Мать и отец: номера в семье.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parents: Option<[usize; 2]>,
    /// Однояйцевый близнец.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub twin: Option<usize>,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Family {
    pub people: Vec<Relative>,
}

/// Почему эти двое не могут завести ребёнка.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Refusal {
    /// Нужны женщина и мужчина.
    Pair,
    /// Кому-то нет 18.
    Young,
    /// Слишком близкая родня.
    Kin,
}

/// Однояйцевые близнецы у всех народов одинаково часты, 3,5–4 на тысячу родов. Разнояйцевые зависят от матери: в Африке их в несколько раз
/// больше, в Восточной Азии меньше (KNOWLEDGE.md, «Почему гены не вырождаются»).
const IDENTICAL: f32 = 0.004;
const FRATERNAL: [f32; 3] = [0.016, 0.002, 0.008];
/// Родня ближе двоюродных семью не заводит: у родных, дядьёв с племянницами и сводных доля общих генов от 1/4.
const TOO_CLOSE: f32 = 0.2;

impl Family {
    /// Человек, чьих предков мы не знаем. Гены находим по внешности, и у одного и того же человека они всегда одни и те же.
    pub fn settle(&mut self, person: Person) -> usize {
        let face = Person { name: String::new(), age: 30.0, ..person.clone() };
        let seed = code::encode(&face).bytes().fold(0xCBF2_9CE4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01B3));
        let mut random = Random::new(seed);
        let (id, luck) = (self.people.len(), luck::at_birth(&mut random));
        self.people.push(Relative { genes: Genome::behind(&person, id as u32, &mut random), person, luck, parents: None, twin: None });
        id
    }

    /// Удача матери и отца этого человека: они спорят за каждую копию, которую он передаёт. Если мы их не знаем, силы равны.
    fn elders(&self, id: usize) -> [i32; 2] {
        self.people[id].parents.map_or([luck::USUAL; 2], |p| p.map(|i| self.people[i].luck))
    }

    /// Доля генов, общих по родству: у родителя с ребёнком и у родных 1/2, у двоюродных 1/8. У однояйцевых 1.
    pub fn kinship(&self, a: usize, b: usize) -> f32 {
        fn shared(family: &Family, a: usize, b: usize) -> f32 {
            if a == b || family.people[a].twin == Some(b) {
                let own = family.people[a].parents.map_or(0.0, |[m, f]| shared(family, m, f));
                return (1.0 + own) / 2.0;
            }
            // Спускаемся от младшего: его номер больше, потому что дети рождаются после родителей.
            let (old, young) = (a.min(b), a.max(b));
            family.people[young].parents.map_or(0.0, |p| p.iter().map(|i| shared(family, old, *i)).sum::<f32>() / 2.0)
        }
        2.0 * shared(self, a, b)
    }

    /// Могут ли эти двое завести ребёнка, и кто из них мать.
    pub fn couple(&self, a: usize, b: usize) -> Result<[usize; 2], Refusal> {
        let sex = |i: usize| self.people[i].person.sex;
        if sex(a) == sex(b) {
            return Err(Refusal::Pair);
        }
        if self.people[a].person.age < ADULT || self.people[b].person.age < ADULT {
            return Err(Refusal::Young);
        }
        if self.kinship(a, b) > TOO_CLOSE {
            return Err(Refusal::Kin);
        }
        Ok(if sex(a) == Sex::Female { [a, b] } else { [b, a] })
    }

    /// Рождение: обычно один ребёнок, изредка двойня. Возвращает номера детей. `age`: в каком возрасте их показать.
    pub fn born(&mut self, a: usize, b: usize, age: f32, random: &mut Random) -> Result<Vec<usize>, Refusal> {
        let parents @ [mother, father] = self.couple(a, b)?;
        let share = self.people[mother].person.ancestry;
        let twins = random.range(0.0, 1.0);
        let identical = twins < IDENTICAL;
        let fraternal = !identical && twins < IDENTICAL + FRATERNAL.iter().zip(share).map(|(f, s)| f * s).sum::<f32>();
        let first = self.people.len();
        for k in 0..1 + (identical || fraternal) as usize {
            let (genes, sex) = if k == 1 && identical {
                (self.people[first].genes.clone(), self.people[first].person.sex)
            } else {
                let sex = *random.pick(&[Sex::Female, Sex::Male]);
                (Genome::child(&self.people[mother].genes, self.elders(mother), &self.people[father].genes, self.elders(father), random), sex)
            };
            let mut person = genes.grow(sex, age, random);
            person.moles = self.moles(parents, random);
            random.live(&mut person);
            let twin = identical.then_some(first + 1 - k);
            self.people.push(Relative { person, genes, luck: luck::at_birth(random), parents: Some(parents), twin });
        }
        Ok((first..self.people.len()).collect())
    }

    /// Родовые родинки: каждая переходит с шансом 1/2. Второй бросок ставит её точно на место (D20 от 5), иначе она сдвигается на 1–2 см.
    /// У каждого пятого появляется новая, своя.
    fn moles(&self, parents: [usize; 2], random: &mut Random) -> Vec<Mole> {
        let mut out: Vec<Mole> = vec![];
        for mole in parents.iter().flat_map(|i| &self.people[*i].person.moles) {
            // Одна и та же родинка могла достаться от обоих.
            let known = out.iter().any(|m| m.at.iter().zip(mole.at).all(|(a, b)| (a - b).abs() < 0.05));
            if known || random.range(0.0, 1.0) >= 0.5 {
                continue;
            }
            let exact = random.next() % 20 + 1 >= 5;
            let away = if exact { 0.0 } else { random.range(0.10, 0.20) };
            let turn = random.range(0.0, std::f32::consts::TAU);
            out.push(Mole { at: [mole.at[0] + away * turn.cos(), mole.at[1] + away * turn.sin(), mole.at[2]], size: mole.size });
        }
        if random.range(0.0, 1.0) < 0.2 {
            let at = *random.pick(&SPOTS);
            out.push(Mole { at: at.map(|v| v + random.range(-0.12, 0.12)), size: random.range(1.2, 2.4) });
        }
        out.truncate(MAX_MOLES);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sliders::Slider;

    fn person(random: &mut Random, sex: Sex, ancestry: [f32; 3]) -> Person {
        loop {
            let p = random.settler(ancestry);
            if p.sex == sex {
                return p;
            }
        }
    }

    fn couple(random: &mut Random) -> Family {
        let mut family = Family::default();
        for sex in [Sex::Female, Sex::Male] {
            let p = person(random, sex, [0.0, 0.0, 1.0]);
            family.settle(p);
        }
        family
    }

    #[test]
    fn the_same_person_always_hides_the_same_genes() {
        let p = Random::new(3).person();
        let (mut a, mut b) = (Family::default(), Family::default());
        a.settle(p.clone());
        b.settle(Person { name: "Другое имя".into(), age: 61.0, ..p });
        assert_eq!((&a.people[0].genes, a.people[0].luck), (&b.people[0].genes, b.people[0].luck));
    }

    #[test]
    fn kin_is_counted_through_the_tree() {
        let mut random = Random::new(4);
        let mut family = couple(&mut random);
        let mut kids: Vec<usize> = vec![];
        while !(kids.iter().any(|k| family.people[*k].person.sex == Sex::Male) && kids.iter().any(|k| family.people[*k].person.sex == Sex::Female)) {
            kids.extend(family.born(0, 1, 30.0, &mut random).unwrap());
        }
        let of = |family: &Family, sex: Sex| *kids.iter().find(|k| family.people[**k].person.sex == sex).unwrap();
        let (son, daughter) = (of(&family, Sex::Male), of(&family, Sex::Female));
        assert_eq!((family.kinship(0, 1), family.kinship(0, son), family.kinship(son, daughter)), (0.0, 0.5, 0.5));
        assert_eq!(family.couple(son, daughter), Err(Refusal::Kin));
        assert_eq!((family.couple(0, son), family.couple(0, 0)), (Err(Refusal::Kin), Err(Refusal::Pair)));
        // Двоюродные: у сына и дочери свои семьи.
        let (wife, husband) = (person(&mut random, Sex::Female, [0.0, 0.0, 1.0]), person(&mut random, Sex::Male, [0.0, 0.0, 1.0]));
        let (wife, husband) = (family.settle(wife), family.settle(husband));
        let (a, b) = (family.born(wife, son, 30.0, &mut random).unwrap()[0], family.born(daughter, husband, 30.0, &mut random).unwrap()[0]);
        assert_eq!(family.kinship(a, b), 0.125);
        family.people[a].person.sex = Sex::Female;
        family.people[b].person.sex = Sex::Male;
        assert_eq!(family.couple(a, b), Ok([a, b]), "двоюродным можно");
        family.people[a].person.age = 17.0;
        assert_eq!(family.couple(a, b), Err(Refusal::Young));
    }

    #[test]
    fn identical_twins_are_doubles_and_ordinary_siblings_are_not() {
        let mut random = Random::new(5);
        let mut family = couple(&mut random);
        let (mut same, mut pairs, mut births) = (vec![], 0, 0);
        while same.len() < 12 {
            births += 1;
            let kids = family.born(0, 1, 30.0, &mut random).unwrap();
            pairs += (kids.len() == 2) as usize;
            if kids.len() == 2 && family.people[kids[0]].twin == Some(kids[1]) {
                same.push((kids[0], kids[1]));
            }
        }
        for (a, b) in &same {
            assert_eq!(family.people[*a].genes, family.people[*b].genes);
            assert_eq!((family.kinship(*a, *b), family.people[*b].twin), (1.0, Some(*a)));
        }
        let differ = |a: usize, b: usize| family.people[a].person.differences(&family.people[b].person).len() as f32;
        let twins = same.iter().map(|(a, b)| differ(*a, *b)).sum::<f32>() / same.len() as f32;
        let siblings = (2..400).map(|k| differ(k, k + 1)).sum::<f32>() / 398.0;
        assert!(twins < 3.0 && siblings > 5.0, "заметных отличий у близнецов {twins:.1}, у родных {siblings:.1}");
        let share = pairs as f32 / births as f32;
        assert!((0.006..0.022).contains(&share), "двоен {share:.4}");
    }

    #[test]
    fn family_moles_come_back_to_their_places() {
        let mut random = Random::new(6);
        let mut family = couple(&mut random);
        let mole = Mole { at: [0.2, 4.0, 1.3], size: 2.0 };
        family.people[0].person.moles = vec![mole];
        family.people[1].person.moles = vec![];
        let (mut exact, mut near) = (0, 0);
        for _ in 0..1000 {
            let kid = family.born(0, 1, 20.0, &mut random).unwrap()[0];
            let away = family.people[kid].person.moles.iter().filter(|m| m.size == 2.0).map(|m| m.at.iter().zip(mole.at).map(|(a, b)| (a - b).powi(2)).sum::<f32>().sqrt()).fold(9.0, f32::min);
            exact += (away == 0.0) as usize;
            near += (away > 0.0 && away < 0.21) as usize;
        }
        assert!((360..440).contains(&exact) && (70..130).contains(&near), "на месте {exact}, рядом {near}");
        assert!(family.people.iter().skip(2).all(|r| r.person.get(Slider::NoseLength) >= 0.0));
    }
}
