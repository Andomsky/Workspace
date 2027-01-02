//! Родословная: что новорождённому достаётся от предков дальше родителей.
//!
//! Обычно ген идёт вниз по роду сам, от родителя к ребёнку, и до потомка через n поколений доходит с шансом 1/2ⁿ. Сверх того каждый предок
//! может отдать кусок своей черты прямо новорождённому, и чем дальше он в родовом дереве, тем реже (`elders`). А вид черты, который в роду
//! был и ни в одной копии у родителей не остался, не пропадает совсем: он помнится в `Lineage` и приходит не реже одного раза на тысячу.
//! Решение владельца, 02.01.2027.

use crate::genes;
use crate::genome::{Genome, LOCI};
use crate::parts::Part;
use crate::person::Person;
use crate::random::Random;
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
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Lineage(Vec<Vec<Carrier>>);

/// Предок, который отдаёт новорождённому кусок черты сам, через голову родителя.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Elder<T> {
    pub part: Part,
    pub who: T,
    /// Сколько поколений до него от ребёнка: дед 2, прадед 3.
    pub back: usize,
    /// По чьей линии он предок: 0 матери, 1 отца.
    pub side: usize,
}

/// Кто из предков вмешается в это рождение. Учитываются все, кого мы знаем. Дед отдаёт кусок каждой черты с шансом 1/16, прадед 1/64, и так
/// вчетверо реже с каждым поколением. Предков там вдвое больше, поэтому на всё поколение шанс падает вдвое. Ген при этом берётся любой, а не
/// только редкий: иначе редкое множилось бы и народ менялся.
pub fn elders<T: Copy>(parents: [T; 2], above: impl Fn(T) -> Option<[T; 2]>, random: &mut Random) -> Vec<Elder<T>> {
    let mut out = vec![];
    for part in Part::ALL.into_iter().filter(|p| *p != Part::Albinism) {
        for (side, parent) in parents.into_iter().enumerate() {
            if random.next() % 4 > 0 {
                continue;
            }
            let (mut who, mut back) = (parent, 1);
            while let Some(up) = above(who) {
                (who, back) = (up[(random.next() % 2) as usize], back + 1);
                if random.next() % 2 == 0 {
                    out.push(Elder { part, who, back, side });
                    break;
                }
            }
        }
    }
    out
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

    /// Что было в роду этой пары, а копий такого вида нет ни у матери, ни у отца. `who` это тот, с кого ген в роду начался. `known`: виды
    /// человека, от которого пошла копия.
    pub fn lost<'a>(parents: [(&Lineage, &Genome); 2], known: impl Fn(u32) -> Option<&'a Kinds>) -> Vec<Elder<u32>> {
        let [(mother, hers), (father, his)] = parents;
        Part::ALL.into_iter().enumerate().filter(|(_, part)| !matches!(part, Part::Asymmetry | Part::Albinism)).flat_map(|(k, part)| {
            let copies = LOCI.iter().enumerate().filter(|(_, l)| l.part == part).flat_map(|(i, _)| [&hers.pairs[i], &his.pairs[i]]).flatten();
            let owners: BTreeSet<u32> = copies.map(|a| a.from).collect();
            let carried: BTreeSet<u16> = owners.into_iter().filter_map(|who| known(who).map(|kinds| kinds[k])).collect();
            nearest(&mother.0[k], &father.0[k]).into_iter().filter(|(c, _)| !carried.contains(&c.kind))
                .map(|(c, side)| Elder { part, who: c.who, back: c.back as usize + 1, side }).collect::<Vec<_>>()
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

    /// Чем дальше предок, тем реже он отдаёт что-то сам: дед с шансом 1/16, дальше вчетверо реже с каждым поколением.
    #[test]
    fn the_farther_the_elder_the_rarer() {
        let mut random = Random::new(4);
        // Полное дерево: у человека k родители 2k и 2k+1, у новорождённого это 2 и 3. Знаем десять поколений.
        let above = |k: u32| (k < 1 << 9).then_some([2 * k, 2 * k + 1]);
        let count = 20_000;
        let mut by = [0usize; 12];
        for _ in 0..count {
            for e in elders([2, 3], above, &mut random) {
                assert_eq!((e.back, e.side), (e.who.ilog2() as usize, (e.who >> (e.back - 1)) as usize - 2));
                by[e.back] += 1;
            }
        }
        for back in 2..6 {
            let one = by[back] as f32 / (count * 25 * (1 << back)) as f32;
            assert!((one * 4f32.powi(back as i32) - 1.0).abs() < 0.06, "{back}: {one}");
        }
    }
}
