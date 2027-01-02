//! Родословная видов. У каждой черты есть виды: римский нос, миндалевидные глаза. Здесь помним, какие из них были в роду и кто из
//! предков был таким, даже если ни одной копии этого гена у родителей уже не осталось: такой ген не пропадает совсем
//! (решение владельца, 02.01.2027).

use crate::genes;
use crate::genome::{Genome, LOCI};
use crate::parts::Part;
use crate::person::Person;
use std::collections::BTreeSet;

/// Виды всех черт одного человека, по номеру на каждую часть из `Part::ALL`.
pub type Kinds = Vec<u16>;

pub fn kinds(p: &Person) -> Kinds {
    Part::ALL.into_iter().map(|part| genes::kind(p, part)).collect()
}

/// Кто в роду был таким и сколько поколений назад. У самого человека 0.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Carrier {
    kind: u16,
    who: u32,
    back: u16,
}

/// Какие виды каждой черты были в роду человека. Помним ближайшего носителя.
#[derive(Clone, PartialEq, Debug)]
pub struct Lineage(Vec<Vec<Carrier>>);

/// Ген, который был в роду, но обычным путём до ребёнка уже не дойдёт.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Lost {
    pub part: Part,
    pub who: u32,
    /// Сколько поколений до него от ребёнка: дед 2, прадед 3.
    pub back: usize,
    /// По чьей линии он предок: 0 матери, 1 отца.
    pub side: usize,
}

impl Lineage {
    /// Человек, с которого род начинается.
    pub fn founder(who: u32, kinds: &Kinds) -> Lineage {
        Lineage(kinds.iter().map(|kind| vec![Carrier { kind: *kind, who, back: 0 }]).collect())
    }

    /// Человек изменил эту черту сам (или его изменили руками): дальше в роду он носитель нового вида.
    pub fn add(&mut self, part: Part, kind: u16, who: u32) {
        let own = &mut self.0[index(part)];
        own.retain(|c| c.kind != kind);
        own.push(Carrier { kind, who, back: 0 });
    }

    /// Род ребёнка: всё, что было у матери и у отца, на поколение дальше.
    pub fn child(mother: &Lineage, father: &Lineage) -> Lineage {
        Lineage(mother.0.iter().zip(&father.0).map(|(m, f)| {
            let mut all: Vec<Carrier> = nearest(m, f).into_iter().map(|(c, _)| Carrier { back: c.back + 1, ..c }).collect();
            all.sort_by_key(|c| c.kind);
            all
        }).collect())
    }

    /// Что было в роду этой пары, а копий такого вида нет ни у матери, ни у отца. `known`: виды человека, от которого пошла копия.
    pub fn lost<'a>(parents: [(&Lineage, &Genome); 2], known: impl Fn(u32) -> Option<&'a Kinds>) -> Vec<Lost> {
        let [(mother, hers), (father, his)] = parents;
        Part::ALL.into_iter().enumerate().filter(|(_, part)| !matches!(part, Part::Asymmetry | Part::Albinism)).flat_map(|(k, part)| {
            let copies = LOCI.iter().enumerate().filter(|(_, l)| l.part == part).flat_map(|(i, _)| [&hers.pairs[i], &his.pairs[i]]).flatten();
            let owners: BTreeSet<u32> = copies.map(|a| a.from).collect();
            let carried: BTreeSet<u16> = owners.into_iter().filter_map(|who| known(who).map(|kinds| kinds[k])).collect();
            nearest(&mother.0[k], &father.0[k]).into_iter().filter(|(c, _)| !carried.contains(&c.kind))
                .map(|(c, side)| Lost { part, who: c.who, back: c.back as usize + 1, side }).collect::<Vec<_>>()
        }).collect()
    }
}

fn index(part: Part) -> usize {
    Part::ALL.iter().position(|p| *p == part).expect("часть из списка")
}

/// Ближайший носитель каждого вида и с чьей он стороны. Если оба одинаково далеко, сторону решает его номер, чтобы любимой не было.
fn nearest(mother: &[Carrier], father: &[Carrier]) -> Vec<(Carrier, usize)> {
    let other = |own: &[Carrier], c: &Carrier| own.iter().find(|o| o.kind == c.kind).copied();
    let hers = mother.iter().map(|m| match other(father, m) {
        Some(f) if f.back < m.back || f.back == m.back && (f.who + m.who) % 2 == 1 => (f, 1),
        _ => (*m, 0),
    });
    hers.chain(father.iter().filter(|f| other(mother, f).is_none()).map(|f| (*f, 1))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn carrier(line: &Lineage, part: Part, kind: u16) -> Option<(u32, u16)> {
        line.0[index(part)].iter().find(|c| c.kind == kind).map(|c| (c.who, c.back))
    }

    #[test]
    fn a_line_remembers_the_nearest_carrier() {
        let one = |who: u32, kind: u16| Lineage::founder(who, &vec![kind; Part::ALL.len()]);
        // Мать от людей вида 5 и 6, отец от 7 и от внука человека вида 5.
        let mother = Lineage::child(&one(0, 5), &one(1, 6));
        let father = Lineage::child(&one(2, 7), &Lineage::child(&one(3, 6), &one(4, 5)));
        let child = Lineage::child(&mother, &father);
        assert_eq!(carrier(&child, Part::Nose, 5), Some((0, 2)), "носитель поближе");
        assert_eq!(carrier(&child, Part::Nose, 7), Some((2, 2)));
        assert_eq!(carrier(&child, Part::Nose, 9), None);
        assert_eq!(child.0[index(Part::Nose)].len(), 3);
    }
}
