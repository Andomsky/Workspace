//! Семья: кто чей ребёнок, как рождаются дети и в кого они пошли. Здесь же лежат и чужие друг другу люди: пока у них нет общих
//! детей, это просто несколько отдельных семей.

use crate::code;
use crate::genome::{self, Dispute, ECHO, Echo, Genome, LOCI};
use crate::lineage::{self, Elder, Kinds, Lineage};
use crate::luck;
use crate::names;
use crate::parts::Part;
use crate::person::{ADULT, MAX_MOLES, Mole, NOTICEABLE, Person, Sex};
use crate::place::SPOTS;
use crate::random::Random;
use crate::sliders::{Role, Slider};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Номер человека. Дети всегда старше по номеру, чем родители.
pub type Id = u32;

/// Человек со своими генами и роднёй. Предков храним и после смерти: по ним видно, откуда черта.
#[derive(Clone, PartialEq, Debug)]
pub struct Relative {
    pub person: Person,
    /// Гены с рождения. У того, чьих родителей мы не знаем, их находим, когда они впервые понадобятся.
    genes: Option<Genome>,
    /// Каким он родился, если потом его внешность изменили руками.
    birth: Option<Box<Person>>,
    /// Удача от 0 до 20, случайная при рождении.
    pub luck: i32,
    /// Мать и отец.
    pub parents: Option<[Id; 2]>,
    /// Однояйцевый близнец.
    pub twin: Option<Id>,
    /// Муж или жена.
    pub partner: Option<Id>,
    /// Зерно, с которым сложились его гены: по нему можно повторить все споры предков.
    seed: u32,
    /// Что в нём настроили руками: прежде чем это стереть, редактор спросит.
    pub by_hand: BTreeSet<String>,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(from = "Stored", into = "Stored")]
pub struct Family {
    pub people: BTreeMap<Id, Relative>,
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

/// В кого у человека эта часть внешности.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Likeness {
    /// На глаз одинаково и у матери, и у отца, и у него.
    Both,
    /// Вылитый предок: среди чужих людей так похож только один из пятидесяти.
    Copy(Id),
    /// Похоже на этого предка: среди чужих так похож один из шести.
    Close(Id),
    /// Посередине между матерью и отцом: ближе к каждому из них, чем они друг к другу.
    Between,
    /// Ни на кого: копии смешались по-своему.
    Own,
}

/// Однояйцевые близнецы у всех народов одинаково часты, 3,5–4 на тысячу родов. Разнояйцевые зависят от матери: в Африке их в несколько раз
/// больше, в Восточной Азии меньше (KNOWLEDGE.md, «Почему гены не вырождаются»).
const IDENTICAL: f32 = 0.004;
const FRATERNAL: [f32; 3] = [0.016, 0.002, 0.008];
/// Мальчиков рождается чуть больше: 105 на 100 девочек, и так у всех народов.
const BOYS: f32 = 0.512;
/// Родня ближе двоюродных семью не заводит: у родных, дядьёв с племянницами и сводных доля общих генов от 1/4.
const TOO_CLOSE: f32 = 0.2;

impl Family {
    /// Человек, чьих предков мы не знаем.
    pub fn settle(&mut self, person: Person) -> Id {
        let luck = luck::at_birth(&mut Random::new(seed(&person)));
        self.add(Relative { person, genes: None, birth: None, luck, parents: None, twin: None, partner: None, seed: 0, by_hand: BTreeSet::new() })
    }

    /// Добавляет людей из другого списка. Их номера сдвигаются на число, которое возвращается.
    pub fn join(&mut self, other: Family) -> Id {
        let shift = self.people.last_key_value().map_or(0, |last| last.0 + 1);
        for (id, mut r) in other.people {
            r.parents = r.parents.map(|p| p.map(|i| i + shift));
            r.twin = r.twin.map(|i| i + shift);
            r.partner = r.partner.map(|i| i + shift);
            r.genes.iter_mut().flat_map(|g| g.pairs.iter_mut().flatten()).for_each(|a| a.from += shift);
            self.people.insert(id + shift, r);
        }
        shift
    }

    fn add(&mut self, relative: Relative) -> Id {
        let id = self.people.last_key_value().map_or(0, |last| last.0 + 1);
        self.people.insert(id, relative);
        id
    }

    /// Человека изменили в редакторе. Его дети уже родились и не меняются, а новым он передаст то, каким стал.
    pub fn edit(&mut self, id: Id, person: Person) {
        let Some(r) = self.people.get_mut(&id) else { return };
        if r.genes.is_some() {
            let birth = r.birth.take().unwrap_or_else(|| Box::new(r.person.clone()));
            r.birth = (!same_look(&birth, &person)).then_some(birth);
        }
        r.person = person;
    }

    /// Что человек передаст детям. Гены того, чьих предков мы не знаем, находим по внешности, и у одного и того же человека они всегда
    /// одни и те же.
    pub fn genes(&mut self, id: Id) -> Genome {
        let r = self.people.get_mut(&id).expect("человек есть в семье");
        let mut random = Random::new(seed(&r.person));
        match (&r.genes, &r.birth) {
            (Some(genes), None) => genes.clone(),
            (Some(genes), Some(birth)) => genes.mended(birth, &r.person, id, &mut random),
            (None, _) => r.genes.insert(Genome::behind(&r.person, id, &mut random)).clone(),
        }
    }

    /// Удача матери и отца этого человека: они спорят за каждую копию, которую он передаёт. Если мы их не знаем, силы равны.
    fn elders(&self, id: Id) -> [i32; 2] {
        self.people[&id].parents.map_or([luck::USUAL; 2], |p| p.map(|i| self.people[&i].luck))
    }

    pub fn parents(&self, id: Id) -> Option<[Id; 2]> {
        self.people.get(&id)?.parents
    }

    pub fn children(&self, id: Id) -> Vec<Id> {
        self.people.iter().filter(|(_, r)| r.parents.is_some_and(|p| p.contains(&id))).map(|(k, _)| *k).collect()
    }

    /// Братья и сёстры, в том числе сводные.
    pub fn siblings(&self, id: Id) -> Vec<Id> {
        let Some(own) = self.parents(id) else { return vec![] };
        self.people.iter().filter(|(k, r)| **k != id && r.parents.is_some_and(|p| p.iter().any(|i| own.contains(i)))).map(|(k, _)| *k).collect()
    }

    /// Все предки, которых мы знаем, и через сколько поколений: родители 1, бабушки и дедушки 2.
    pub fn ancestors(&self, id: Id) -> BTreeMap<Id, usize> {
        let (mut found, mut now) = (BTreeMap::new(), vec![id]);
        for far in 1.. {
            now = now.iter().filter_map(|i| self.parents(*i)).flatten().filter(|i| !found.contains_key(i)).collect();
            if now.is_empty() {
                return found;
            }
            found.extend(now.iter().map(|i| (*i, far)));
        }
        found
    }

    /// Нет ни пары, ни родителей, ни детей.
    pub fn alone(&self, id: Id) -> bool {
        self.people.get(&id).is_none_or(|r| r.partner.is_none() && r.parents.is_none()) && self.children(id).is_empty()
    }

    /// Отдельные семьи: люди, связанные родством или браком.
    pub fn houses(&self) -> Vec<Vec<Id>> {
        let mut house: BTreeMap<Id, Id> = self.people.keys().map(|k| (*k, *k)).collect();
        for (id, r) in &self.people {
            for other in r.parents.into_iter().flatten().chain(r.partner) {
                let (a, b) = (house[id], house[&other]);
                house.values_mut().filter(|h| **h == a || **h == b).for_each(|h| *h = a.min(b));
            }
        }
        let mut out: BTreeMap<Id, Vec<Id>> = BTreeMap::new();
        house.into_iter().for_each(|(id, h)| out.entry(h).or_default().push(id));
        out.into_values().collect()
    }

    /// Создаёт пару. Прежние пары обоих расходятся, дети остаются детьми обоих родителей.
    pub fn marry(&mut self, a: Id, b: Id) {
        self.divorce(a);
        self.divorce(b);
        for (x, y) in [(a, b), (b, a)] {
            if let Some(r) = self.people.get_mut(&x) {
                r.partner = Some(y);
            }
        }
    }

    pub fn divorce(&mut self, id: Id) {
        let Some(other) = self.people.get_mut(&id).and_then(|r| r.partner.take()) else { return };
        if let Some(r) = self.people.get_mut(&other) {
            r.partner = None;
        }
    }

    /// Убирает человека. Того, у кого есть дети, убрать нельзя: без него не видно, откуда их черты.
    pub fn remove(&mut self, id: Id) -> bool {
        if !self.children(id).is_empty() {
            return false;
        }
        self.divorce(id);
        self.people.values_mut().filter(|r| r.twin == Some(id)).for_each(|r| r.twin = None);
        self.people.remove(&id).is_some()
    }

    /// Кем `other` приходится человеку `me`. None: не родня или слишком дальняя.
    pub fn relation(&self, me: Id, other: Id) -> Option<&'static str> {
        let male = self.people.get(&other)?.person.sex == Sex::Male;
        let word = |her, him| Some(if male { him } else { her });
        if self.people.get(&me)?.partner == Some(other) {
            return word("жена", "муж");
        }
        match (self.ancestors(me).get(&other), self.ancestors(other).get(&me)) {
            (Some(1), _) => word("мать", "отец"),
            (Some(2), _) => word("бабушка", "дедушка"),
            (Some(3), _) => word("прабабушка", "прадедушка"),
            (Some(_), _) => word("предок", "предок"),
            (_, Some(1)) => word("дочь", "сын"),
            (_, Some(2)) => word("внучка", "внук"),
            (_, Some(3)) => word("правнучка", "правнук"),
            (_, Some(_)) => word("потомок", "потомок"),
            _ if self.siblings(me).contains(&other) => word("сестра", "брат"),
            _ => None,
        }
    }

    /// Доля генов, общих по родству: у родителя с ребёнком и у родных 1/2, у двоюродных 1/8. У однояйцевых 1.
    pub fn kinship(&self, a: Id, b: Id) -> f32 {
        fn shared(family: &Family, a: Id, b: Id) -> f32 {
            if a == b || family.people[&a].twin == Some(b) {
                let own = family.people[&a].parents.map_or(0.0, |[m, f]| shared(family, m, f));
                return (1.0 + own) / 2.0;
            }
            // Спускаемся от младшего: его номер больше, потому что дети рождаются после родителей.
            let (old, young) = (a.min(b), a.max(b));
            family.people[&young].parents.map_or(0.0, |p| p.iter().map(|i| shared(family, old, *i)).sum::<f32>() / 2.0)
        }
        2.0 * shared(self, a, b)
    }

    /// Насколько этот незнакомец не во вкусе человека: нравятся те, кто похож на него самого или на его родителя другого пола
    /// (просьба владельца, 02.01.2027). Меньше значит приятнее, двое чужих в среднем около единицы.
    pub fn dislike(&self, id: Id, stranger: &Person) -> f32 {
        let Some(me) = self.people.get(&id) else { return 1.0 };
        let parent = me.parents.map(|p| &self.people[&p[(me.person.sex == Sex::Female) as usize]].person);
        [Some(&me.person), parent].into_iter().flatten().map(|ideal| genome::unlike(ideal, stranger)).fold(f32::MAX, f32::min)
    }

    /// Могут ли эти двое завести ребёнка, и кто из них мать.
    pub fn couple(&self, a: Id, b: Id) -> Result<[Id; 2], Refusal> {
        let (sex, age) = (|i: Id| self.people[&i].person.sex, |i: Id| self.people[&i].person.age);
        if sex(a) == sex(b) {
            return Err(Refusal::Pair);
        }
        if age(a) < ADULT || age(b) < ADULT {
            return Err(Refusal::Young);
        }
        if self.kinship(a, b) > TOO_CLOSE {
            return Err(Refusal::Kin);
        }
        Ok(if sex(a) == Sex::Female { [a, b] } else { [b, a] })
    }

    /// Рождение: обычно один ребёнок, изредка двойня. Возвращает номера детей. `age`: в каком возрасте их показать.
    pub fn born(&mut self, a: Id, b: Id, age: f32, random: &mut Random) -> Result<Vec<Id>, Refusal> {
        let parents = self.couple(a, b)?;
        let (roots, share) = (self.roots(parents), self.people[&parents[0]].person.ancestry);
        let twins = random.range(0.0, 1.0);
        let identical = twins < IDENTICAL;
        let fraternal = !identical && twins < IDENTICAL + FRATERNAL.iter().zip(share).map(|(f, s)| f * s).sum::<f32>();
        let mut kids: Vec<Id> = vec![];
        for _ in 0..1 + (identical || fraternal) as usize {
            let twin = kids.first().copied().filter(|_| identical);
            // Близнецы складываются из одного зерна, поэтому и гены, и пол у них одни.
            let seed = twin.map_or_else(|| random.next() as u32, |first| self.people[&first].seed);
            let (genes, sex) = roots.conceive(seed, |_| {});
            let mut person = genes.grow(sex, age, random);
            person.moles = self.moles(parents, random);
            random.live(&mut person);
            let taken: Vec<&str> = self.people.values().map(|r| r.person.name.as_str()).collect();
            person.name = names::pick(person.ancestry, sex, &taken, random).into();
            let id = self.add(Relative { person, genes: Some(genes), birth: None, luck: luck::at_birth(random), parents: Some(parents), twin, partner: None, seed, by_hand: BTreeSet::new() });
            if let Some(first) = twin.and_then(|t| self.people.get_mut(&t)) {
                first.twin = Some(id);
            }
            kids.push(id);
        }
        Ok(kids)
    }

    /// Гены всего рода этой пары: от всех них новорождённому что-то может достаться.
    fn roots(&mut self, parents @ [mother, father]: [Id; 2]) -> Roots {
        let all: BTreeSet<Id> = parents.iter().flat_map(|p| self.ancestors(*p).into_keys().chain([*p])).collect();
        let genes: BTreeMap<Id, Genome> = all.iter().map(|i| (*i, self.genes(*i))).collect();
        let kinds: BTreeMap<Id, Kinds> = all.iter().map(|i| (*i, lineage::kinds(&self.people[i].person))).collect();
        let mut lines: BTreeMap<Id, Lineage> = BTreeMap::new();
        // Номера детей больше родительских, поэтому род родителей к этому времени уже собран.
        for id in &all {
            let mut line = self.people[id].parents.map_or_else(|| Lineage::founder(*id, &kinds[id]), |[m, f]| Lineage::child(&lines[&m], &lines[&f]));
            // Черту изменили руками: дальше это новый ген, и начинается он с этого человека.
            for (k, part) in Part::ALL.into_iter().enumerate() {
                if LOCI.iter().zip(&genes[id].pairs).any(|(l, pair)| l.part == part && pair.iter().any(|a| a.from == *id)) {
                    line.add(part, kinds[id][k], *id);
                }
            }
            lines.insert(*id, line);
        }
        let lost = Lineage::lost([(&lines[&mother], &genes[&mother]), (&lines[&father], &genes[&father])], |who| kinds.get(&who));
        Roots { parents, luck: parents.map(|i| self.elders(i)), above: all.iter().map(|i| (*i, self.people[i].parents)).collect(), genes, lost }
    }

    /// Копии, которые пришли человеку прямо от предка, через голову родителя: номер гена, сторона (0 матери, 1 отца) и чья это копия.
    pub fn direct(&mut self, id: Id) -> Vec<(usize, usize, Id)> {
        let Some(parents) = self.parents(id) else { return vec![] };
        let (own, both) = (self.genes(id), parents.map(|i| self.genes(i)));
        own.pairs.iter().enumerate().flat_map(|(k, pair)| [(k, 0, pair[0].from), (k, 1, pair[1].from)])
            .filter(|(k, side, from)| *from != id && both[*side].pairs[*k].iter().all(|a| a.from != *from)).collect()
    }

    /// Древние гены: какие части внешности достались человеку от предка, хотя ни у матери, ни у отца ни одной такой копии уже не было.
    pub fn ancient(&mut self, id: Id) -> Vec<(Part, Id)> {
        let Some(parents) = self.parents(id) else { return vec![] };
        let both = parents.map(|i| self.genes(i));
        let mut out: Vec<(Part, Id)> = self.direct(id).into_iter().map(|(k, _, from)| (LOCI[k].part, from)).filter(|(part, from)| {
            !LOCI.iter().enumerate().any(|(k, l)| l.part == *part && both.iter().any(|g| g.pairs[k].iter().any(|a| a.from == *from)))
        }).collect();
        out.sort();
        out.dedup();
        out
    }

    /// Каких детей ждать этой паре: рождаем их в уме столько раз. В семью они не попадают.
    pub fn chances(&mut self, a: Id, b: Id, count: usize, random: &mut Random) -> Result<Vec<(Person, Genome)>, Refusal> {
        let parents = self.couple(a, b)?;
        let roots = self.roots(parents);
        Ok((0..count).map(|_| {
            let (genes, sex) = roots.conceive(random.next() as u32, |_| {});
            (genes.grow(sex, 30.0, random), genes)
        }).collect())
    }

    /// Все споры предков за гены этого человека, как они прошли при рождении. None: родителей мы не знаем или одного из них с тех пор
    /// изменили руками, и повторить броски нельзя.
    pub fn disputes(&mut self, id: Id) -> Option<Vec<Dispute>> {
        let parents = self.parents(id)?;
        let roots = self.roots(parents);
        let r = &self.people[&id];
        let mut log = vec![];
        let (genes, _) = roots.conceive(r.seed, |d| log.push(d));
        let born = r.genes.as_ref()?;
        let same = genes.pigment == born.pigment && genes.pairs.iter().flatten().zip(born.pairs.iter().flatten()).all(|(a, b)| a.from == b.from && a.values.iter().zip(&b.values).all(|(x, y)| (x - y).abs() < 0.2));
        same.then_some(log)
    }

    /// Родовые родинки: каждая переходит с шансом 1/2. Второй бросок ставит её точно на место (D20 от 5), иначе она сдвигается на 1–2 см.
    /// У каждого пятого появляется новая, своя.
    fn moles(&self, parents: [Id; 2], random: &mut Random) -> Vec<Mole> {
        let mut out: Vec<Mole> = vec![];
        for mole in parents.iter().flat_map(|i| &self.people[i].person.moles) {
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

    /// В кого у человека каждая видимая часть внешности. Смотрим только на тех предков, чьи копии этого гена у него есть: сходство с
    /// остальными случайное. У того, чьих предков мы не знаем, список пустой.
    pub fn likeness(&mut self, id: Id) -> Vec<(Part, Likeness)> {
        let Some(parents) = self.parents(id) else { return vec![] };
        let genes = self.genes(id);
        let ancestors = self.ancestors(id);
        // Через кого могла прийти копия: её первый владелец это сам предок или кто-то из его предков.
        let lines: Vec<(Id, BTreeSet<Id>)> = ancestors.keys().map(|a| (*a, self.ancestors(*a).into_keys().chain([*a]).collect())).collect();
        let me = &self.people[&id].person;
        let [mother, father] = parents.map(|i| &self.people[&i].person);
        genome::SEEN.into_iter().map(|part| {
            if alike_to_the_eye(part, me, mother) && alike_to_the_eye(part, me, father) {
                return (part, Likeness::Both);
            }
            let owners: BTreeSet<Id> = genome::LOCI.iter().zip(&genes.pairs).filter(|(l, _)| l.part == part).flat_map(|(_, pair)| pair).map(|a| a.from).collect();
            let near = lines.iter().filter(|(_, line)| owners.iter().any(|o| line.contains(o)))
                .map(|(a, _)| (*a, genome::strangers_as_alike(part, me, &self.people[a].person))).min_by(|a, b| a.1.total_cmp(&b.1));
            (part, match near {
                Some((a, share)) if share <= 0.02 => Likeness::Copy(a),
                Some((a, share)) if share <= 0.17 => Likeness::Close(a),
                _ if [mother, father].iter().all(|p| genome::apart(part, me, p) < 0.8 * genome::apart(part, mother, father)) => Likeness::Between,
                _ => Likeness::Own,
            })
        }).collect()
    }

    /// Редкое, что есть у этого человека, и у кого из предков оно тоже видно. Пустой список предков: у них оно было скрыто.
    pub fn rare(&self, id: Id) -> Vec<(&'static str, Vec<Id>)> {
        const RARE: [(&str, Slider, f32); 6] = [("Рыжие волосы", Slider::HairRed, 60.0), ("Веснушки", Slider::Freckles, 0.5), ("Альбинизм", Slider::Albinism, 0.5), ("Витилиго", Slider::Vitiligo, 0.5), ("Косоглазие", Slider::Squint, 0.5),
            ("Склонность к ожирению", Slider::ObesityRisk, 0.5)];
        let has = |i: Id, s: Slider, least: f32| self.people.get(&i).is_some_and(|r| r.person.get(s) > least);
        let ancestors = self.ancestors(id);
        RARE.into_iter().filter(|(_, s, least)| has(id, *s, *least)).map(|(name, s, least)| (name, ancestors.keys().copied().filter(|a| has(*a, s, least)).collect())).collect()
    }
}

/// Всё, из чего складываются дети одной пары.
struct Roots {
    parents: [Id; 2],
    /// Удача деда и бабушки по матери и по отцу: они спорят за каждую копию.
    luck: [[i32; 2]; 2],
    above: BTreeMap<Id, Option<[Id; 2]>>,
    genes: BTreeMap<Id, Genome>,
    /// Виды черт, которые в роду были, а у этой пары ни одной такой копии уже нет.
    lost: Vec<Elder<Id>>,
}

impl Roots {
    /// Зачатие: от одного зерна всегда один и тот же ребёнок.
    fn conceive(&self, seed: u32, log: impl FnMut(Dispute)) -> (Genome, Sex) {
        let mut random = Random::new(seed as u64);
        let sex = if random.range(0.0, 1.0) < BOYS { Sex::Male } else { Sex::Female };
        let mut elders = lineage::elders(self.parents, |i| self.above[&i], &mut random);
        elders.extend(self.lost.iter().filter(|_| random.range(0.0, 1.0) < ECHO));
        let pieces: Vec<Echo> = elders.iter().map(|e| Echo { part: e.part, genes: &self.genes[&e.who], back: e.back, side: e.side }).collect();
        let [hers, his] = self.parents.map(|i| &self.genes[&i]);
        (Genome::child_with(hers, self.luck[0], his, self.luck[1], &pieces, &mut random, log), sex)
    }
}

/// По этому зерну находим гены и удачу человека без предков: имя, возраст и одежда на них не влияют.
fn seed(person: &Person) -> u64 {
    let face = Person { name: String::new(), age: 30.0, weight: 50.0, muscle: 50.0, hairstyle: String::new(), beard: String::new(), moustache: "none".into(), unshaven: 0.0, trimmed_brows: false, clothes: [[0; 3]; 3], ..person.clone() };
    code::encode(&face).bytes().fold(0xCBF2_9CE4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01B3))
}

/// Передадут ли эти двое детям одно и то же: сравниваем всё, что наследуется.
fn same_look(a: &Person, b: &Person) -> bool {
    a.sex == b.sex && Part::ALL.into_iter().all(|part| a.same_base(b, part)) && Slider::ALL.into_iter().filter(|s| genome::inherited(*s)).all(|s| (a.get(s) - b.get(s)).abs() <= 0.05)
}

/// На глаз эта часть у двоих одинакова: главные черты отличаются меньше, чем на половину ступени, и основа народа одна.
fn alike_to_the_eye(part: Part, a: &Person, b: &Person) -> bool {
    let base: f32 = a.base(part).iter().zip(b.base(part)).map(|(x, y)| (x - y).abs()).sum();
    base < 0.2 && part.sliders().filter(|s| s.info().role == Role::Main || matches!(s, Slider::SkinTone | Slider::HairDark | Slider::HairRed | Slider::EyeDark | Slider::HairCurl)).all(|s| (a.get(s) - b.get(s)).abs() < NOTICEABLE / 2.0)
}

/// Семья в файле. Люди и гены лежат строками: личное хранилище страницы плохо переносит тысячи мелких полей. `layout` говорит, какой
/// ползунок где в строке генов: появятся новые ползунки, и старые семьи не сломаются.
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
struct Stored {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    layout: Vec<String>,
    people: BTreeMap<Id, StoredRelative>,
}

#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
struct StoredRelative {
    /// Код персонажа, такой же, каким делятся с другими.
    person: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    genes: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    birth: Option<String>,
    luck: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    parents: Option<[Id; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    twin: Option<Id>,
    #[serde(skip_serializing_if = "Option::is_none")]
    partner: Option<Id>,
    seed: u32,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    by_hand: BTreeSet<String>,
}

impl From<Family> for Stored {
    fn from(family: Family) -> Stored {
        let people: BTreeMap<Id, StoredRelative> = family.people.into_iter().map(|(id, r)| {
            (id, StoredRelative { person: code::encode(&r.person), genes: r.genes.map(|g| g.pack()), birth: r.birth.map(|b| code::encode(&b)), luck: r.luck, parents: r.parents, twin: r.twin, partner: r.partner, seed: r.seed, by_hand: r.by_hand })
        }).collect();
        Stored { layout: if people.values().any(|r| r.genes.is_some()) { genome::layout() } else { vec![] }, people }
    }
}

impl From<Stored> for Family {
    fn from(stored: Stored) -> Family {
        let layout = stored.layout;
        let mut people: BTreeMap<Id, Relative> = stored.people.into_iter().filter_map(|(id, r)| {
            let person = code::decode(&r.person).ok()?;
            let birth = r.birth.and_then(|b| code::decode(&b).ok()).map(Box::new);
            let genes = r.genes.and_then(|g| Genome::unpack(&g, &layout, birth.as_deref().unwrap_or(&person), id));
            Some((id, Relative { person, birth: birth.filter(|_| genes.is_some()), genes, luck: r.luck, parents: r.parents, twin: r.twin, partner: r.partner, seed: r.seed, by_hand: r.by_hand }))
        }).collect();
        // Файл мог быть повреждён или поправлен руками: связей с теми, кого нет, не оставляем.
        let known: BTreeSet<Id> = people.keys().copied().collect();
        for (id, r) in &mut people {
            r.parents = r.parents.filter(|p| p.iter().all(|i| i < id && known.contains(i)));
            for link in [&mut r.twin, &mut r.partner] {
                *link = link.filter(|i| i != id && known.contains(i));
            }
        }
        Family { people }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(random: &mut Random, sex: Sex, ancestry: [f32; 3]) -> Person {
        loop {
            let p = random.settler(ancestry);
            if p.sex == sex {
                return p;
            }
        }
    }

    const EUROPEAN: [f32; 3] = [0.0, 0.0, 1.0];

    fn couple(random: &mut Random) -> Family {
        let mut family = Family::default();
        for sex in [Sex::Female, Sex::Male] {
            let p = person(random, sex, EUROPEAN);
            family.settle(p);
        }
        family.marry(0, 1);
        family
    }

    /// Мать и отец с сыном и дочерью.
    fn with_children(random: &mut Random) -> (Family, Id, Id) {
        let mut family = couple(random);
        loop {
            family.born(0, 1, 30.0, random).unwrap();
            let of = |sex: Sex| family.children(0).into_iter().find(|k| family.people[k].person.sex == sex);
            if let (Some(son), Some(daughter)) = (of(Sex::Male), of(Sex::Female)) {
                return (family, son, daughter);
            }
        }
    }

    #[test]
    fn the_same_person_always_hides_the_same_genes() {
        let p = Random::new(3).person();
        let (mut a, mut b) = (Family::default(), Family::default());
        a.settle(p.clone());
        b.settle(Person { name: "Другое имя".into(), age: 61.0, weight: 90.0, hairstyle: "bald".into(), ..p });
        assert_eq!((a.genes(0), a.people[&0].luck), (b.genes(0), b.people[&0].luck));
    }

    #[test]
    fn kin_is_counted_through_the_tree() {
        let mut random = Random::new(4);
        let (mut family, son, daughter) = with_children(&mut random);
        assert_eq!((family.kinship(0, 1), family.kinship(0, son), family.kinship(son, daughter)), (0.0, 0.5, 0.5));
        assert_eq!(family.couple(son, daughter), Err(Refusal::Kin));
        assert_eq!((family.couple(0, son), family.couple(0, 0)), (Err(Refusal::Kin), Err(Refusal::Pair)));
        // Двоюродные: у сына и дочери свои семьи.
        let (wife, husband) = (person(&mut random, Sex::Female, EUROPEAN), person(&mut random, Sex::Male, EUROPEAN));
        let (wife, husband) = (family.settle(wife), family.settle(husband));
        let (a, b) = (family.born(wife, son, 30.0, &mut random).unwrap()[0], family.born(daughter, husband, 30.0, &mut random).unwrap()[0]);
        assert_eq!(family.kinship(a, b), 0.125);
        family.people.get_mut(&a).unwrap().person.sex = Sex::Female;
        family.people.get_mut(&b).unwrap().person.sex = Sex::Male;
        assert_eq!(family.couple(a, b), Ok([a, b]), "двоюродным можно");
        family.people.get_mut(&a).unwrap().person.age = 17.0;
        assert_eq!(family.couple(a, b), Err(Refusal::Young));
    }

    #[test]
    fn everyone_knows_who_is_who() {
        let mut random = Random::new(7);
        let (mut family, son, daughter) = with_children(&mut random);
        let wife = person(&mut random, Sex::Female, EUROPEAN);
        let wife = family.settle(wife);
        family.marry(son, wife);
        let grandchild = family.born(son, wife, 20.0, &mut random).unwrap()[0];
        let boy = family.people[&grandchild].person.sex == Sex::Male;
        for (me, other, word) in [(son, 0, "мать"), (son, 1, "отец"), (0, son, "сын"), (0, daughter, "дочь"), (son, daughter, "сестра"), (son, wife, "жена"), (wife, son, "муж"), (0, 1, "муж"),
            (grandchild, 0, "бабушка"), (grandchild, 1, "дедушка"), (0, grandchild, if boy { "внук" } else { "внучка" })] {
            assert_eq!(family.relation(me, other), Some(word), "{me} и {other}");
        }
        assert_eq!((family.relation(0, wife), family.ancestors(grandchild).len()), (None, 4));
        // Чужой человек это отдельная семья. Того, у кого есть дети, убрать нельзя.
        let stranger = family.settle(Person::default());
        assert_eq!(family.houses().len(), 2);
        assert!(family.alone(stranger) && !family.alone(wife) && !family.remove(son) && family.remove(grandchild) && family.remove(stranger));
        assert_eq!((family.houses().len(), family.people[&son].partner), (1, Some(wife)));
        // Две семьи в одном списке: родство и метки копий не путаются.
        let (mut both, copy) = (family.clone(), family.clone());
        let shift = both.join(copy);
        assert_eq!((both.houses().len(), both.relation(son + shift, shift), both.kinship(son, son + shift)), (2, Some("мать"), 0.0));
        assert!(both.genes(son + shift).pairs.iter().flatten().all(|a| a.from >= shift));
        assert!(family.remove(wife) && family.people[&son].partner.is_none());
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
            if kids.len() == 2 && family.people[&kids[0]].twin == Some(kids[1]) {
                same.push((kids[0], kids[1]));
            }
        }
        for (a, b) in &same {
            assert_eq!(family.genes(*a), family.genes(*b));
            assert_eq!((family.kinship(*a, *b), family.people[b].twin), (1.0, Some(*a)));
        }
        let differ = |a: Id, b: Id| family.people[&a].person.differences(&family.people[&b].person).len() as f32;
        let twins = same.iter().map(|(a, b)| differ(*a, *b)).sum::<f32>() / same.len() as f32;
        let siblings = (2..400).map(|k| differ(k, k + 1)).sum::<f32>() / 398.0;
        assert!(twins < 3.0 && siblings > 5.0, "заметных отличий у близнецов {twins:.1}, у родных {siblings:.1}");
        let share = pairs as f32 / births as f32;
        assert!((0.006..0.022).contains(&share), "двоен {share:.4}");
        let boys = family.children(0).iter().filter(|k| family.people[k].person.sex == Sex::Male).count() as f32 / family.children(0).len() as f32;
        assert!((0.47..0.55).contains(&boys), "мальчиков {boys:.3}");
    }

    #[test]
    fn family_moles_come_back_to_their_places() {
        let mut random = Random::new(6);
        let mut family = couple(&mut random);
        let mole = Mole { at: [0.2, 4.0, 1.3], size: 2.0 };
        family.people.get_mut(&0).unwrap().person.moles = vec![mole];
        family.people.get_mut(&1).unwrap().person.moles = vec![];
        let (mut exact, mut near) = (0, 0);
        for _ in 0..1000 {
            let kid = family.born(0, 1, 20.0, &mut random).unwrap()[0];
            let away = family.people[&kid].person.moles.iter().filter(|m| m.size == 2.0).map(|m| m.at.iter().zip(mole.at).map(|(a, b)| (a - b).powi(2)).sum::<f32>().sqrt()).fold(9.0, f32::min);
            exact += (away == 0.0) as usize;
            near += (away > 0.0 && away < 0.21) as usize;
        }
        assert!((360..440).contains(&exact) && (70..130).contains(&near), "на месте {exact}, рядом {near}");
    }

    #[test]
    fn a_face_changed_by_hand_passes_on_but_only_where_it_was_changed() {
        let mut random = Random::new(8);
        let (mut family, son, _) = with_children(&mut random);
        let (before, born) = (family.genes(son), family.people[&son].person.clone());
        // Вес, причёска и возраст генов не трогают.
        family.edit(son, Person { weight: 95.0, age: 70.0, hairstyle: "bald".into(), ..born.clone() });
        assert_eq!(family.genes(son), before);
        let mut p = born.clone();
        p.set(Slider::NoseBridge, 98.0);
        family.edit(son, p);
        let after = family.genes(son);
        for ((locus, old), new) in genome::LOCI.iter().zip(&before.pairs).zip(&after.pairs) {
            assert_eq!(old == new, locus.part != Part::Nose, "{:?}", locus.part);
        }
        assert!(after.pairs.iter().zip(genome::LOCI.iter()).filter(|(_, l)| l.part == Part::Nose).flat_map(|(p, _)| p).all(|a| a.from == son), "новый нос начался с него");
        assert_eq!((after.pigment, after.broken), (before.pigment, before.broken));
        // Правку отменили, и гены снова те, с которыми он родился.
        family.edit(son, born);
        assert_eq!(family.genes(son), before);
    }

    #[test]
    fn the_log_of_disputes_repeats_what_happened_at_birth() {
        let mut random = Random::new(14);
        let (mut family, son, _) = with_children(&mut random);
        let (log, genes) = (family.disputes(son).unwrap(), family.genes(son));
        assert_eq!(log.len(), 2 * genome::LOCI.len());
        let parents = family.parents(son).unwrap().map(|p| family.genes(p));
        for d in &log {
            // Победил предок, чья копия теперь у сына: её числа ближе к его копии, чем к копии проигравшего.
            let (mine, [hers, his]) = (&genes.pairs[d.locus][d.side], &parents[d.side].pairs[d.locus]);
            assert_eq!(mine.base, if d.roll.won { hers.base } else { his.base });
            assert!((1..=20).contains(&d.roll.first) && (1..=20).contains(&d.roll.second) && d.roll.first != d.roll.second + 40);
        }
        let back = log.iter().filter(|d| d.back.won).count() as f32 / log.len() as f32;
        assert!((0.5..0.78).contains(&back), "отыгрались {back:.2}");
        assert!(family.disputes(0).is_none(), "родителей матери мы не знаем");
        let mut mother = family.people[&0].person.clone();
        mother.set(Slider::NoseBridge, 99.0);
        family.edit(0, mother);
        assert!(family.disputes(son).is_none(), "мать изменили, и броски не повторить");
    }

    /// Доля новорождённых, у которых есть хоть один ген носа от предка, который стоит в роду на столько поколений выше. В каждом поколении
    /// потомок находит пару со стороны.
    fn reach(seed: u64, far: usize, count: usize) -> Vec<f32> {
        let mut random = Random::new(seed);
        let mut family = Family::default();
        let first = person(&mut random, Sex::Male, EUROPEAN);
        let (root, mut heir) = (family.settle(first), 0);
        (0..far).map(|_| {
            let other = if family.people[&heir].person.sex == Sex::Male { Sex::Female } else { Sex::Male };
            let stranger = person(&mut random, other, EUROPEAN);
            let spouse = family.settle(stranger);
            let kids = family.chances(heir, spouse, count, &mut random).unwrap();
            heir = family.born(heir, spouse, 30.0, &mut random).unwrap()[0];
            kids.iter().filter(|(_, g)| LOCI.iter().zip(&g.pairs).any(|(l, pair)| l.part == Part::Nose && pair.iter().any(|a| a.from == root))).count() as f32 / count as f32
        }).collect()
    }

    /// Чем дальше носитель гена в родовом дереве, тем реже у новорождённого есть хоть один его ген (слова владельца, 02.01.2027).
    #[test]
    fn a_farther_ancestor_shows_up_less_often() {
        let far = 7;
        let all: Vec<Vec<f32>> = (0..60).map(|seed| reach(seed, far, 30)).collect();
        let mean: Vec<f32> = (0..far).map(|n| all.iter().map(|s| s[n]).sum::<f32>() / all.len() as f32).collect();
        println!("есть хоть один ген носа от предка на столько поколений выше: {mean:.3?}");
        assert!(mean[0] > 0.999 && mean.windows(2).all(|w| w[1] < 0.95 * w[0]), "{mean:.3?}");
        assert!((0.60..0.85).contains(&mean[2]) && mean[6] < 0.20, "прадед и предок в седьмом поколении: {mean:.3?}");
    }

    #[test]
    fn chances_match_the_children_who_are_born() {
        let mut random = Random::new(15);
        let mut family = couple(&mut random);
        let people = family.people.len();
        let all: Vec<Person> = family.chances(0, 1, 600, &mut random).unwrap().into_iter().map(|(p, _)| p).collect();
        assert_eq!((all.len(), family.people.len()), (600, people));
        // Среднее и его ошибка в квадрате: у цвета волос разброс широкий, и тридцать рыжих детей из шестисот заметно двигают среднее.
        let mean = |p: &[Person], s: Slider| {
            let (n, m) = (p.len() as f32, p.iter().map(|p| p.get(s)).sum::<f32>() / p.len() as f32);
            (m, p.iter().map(|p| (p.get(s) - m).powi(2)).sum::<f32>() / (n * n))
        };
        let born: Vec<Person> = (0..600).map(|_| { let id = family.born(0, 1, 30.0, &mut random).unwrap()[0]; family.people[&id].person.clone() }).collect();
        for s in [Slider::NoseBridge, Slider::EyeTilt, Slider::SkinTone, Slider::HairDark] {
            let ((m, e), (n, f)) = (mean(&all, s), mean(&born, s));
            assert!((m - n).abs() < 4.0 * (e + f).sqrt(), "{s:?}: {m:.1} и {n:.1}, ошибка {:.1}", (e + f).sqrt());
        }
        assert_eq!(family.chances(0, 2, 5, &mut random).err(), Some(Refusal::Kin).filter(|_| family.people[&2].person.sex == Sex::Male).or(Some(Refusal::Pair)));
    }

    #[test]
    fn a_saved_family_is_the_same_family() {
        let mut random = Random::new(9);
        let (mut family, son, _) = with_children(&mut random);
        let mut p = family.people[&son].person.clone();
        p.set(Slider::JawWidth, 90.0);
        family.edit(son, p);
        family.people.get_mut(&son).unwrap().by_hand.insert("jaw_width".into());
        let text = serde_json::to_string(&family).unwrap();
        let each = text.len() / family.people.len();
        assert!(each < 5500, "на человека {each} байт");
        let mut back: Family = serde_json::from_str(&text).unwrap();
        for (id, old) in &family.people.clone() {
            let new = &back.people[id];
            assert_eq!((&old.by_hand, old.luck, old.parents, old.partner, old.twin), (&new.by_hand, new.luck, new.parents, new.partner, new.twin));
            let (a, b) = (family.genes(*id), back.genes(*id));
            assert_eq!((a.pigment, a.broken), (b.pigment, b.broken));
            for (x, y) in a.pairs.iter().flatten().zip(b.pairs.iter().flatten()) {
                assert!(x.from == y.from && x.values.iter().zip(&y.values).all(|(v, w)| (v - w).abs() < 0.03));
            }
        }
        // И журнал споров тот же: он повторяется по зерну.
        assert_eq!(family.disputes(son), back.disputes(son));
        // Второй раз числа уже не меняются.
        let again = serde_json::to_string(&back).unwrap();
        assert_eq!(serde_json::from_str::<Family>(&again).unwrap(), back);
    }

    #[test]
    fn a_family_saved_by_an_older_program_is_still_read() {
        let mut random = Random::new(10);
        let (mut family, son, _) = with_children(&mut random);
        let mut stored = Stored::from(family.clone());
        // Раньше у первого гена не было ползунка: убираем его из списка и из чисел, а ещё один тогда назывался иначе.
        let gone = genome::LOCI[0].sliders[0];
        let genes = family.genes(son);
        let old = Genome { pairs: genes.pairs.iter().enumerate().map(|(k, pair)| if k == 0 { pair.clone().map(|mut a| { a.values.remove(0); a }) } else { pair.clone() }).collect(), ..genes.clone() };
        stored.layout[0] = stored.layout[0].split(' ').skip(1).collect::<Vec<_>>().join(" ");
        stored.layout[1] = stored.layout[1].replace("jaw_width", "renamed_since");
        stored.people.retain(|id, _| *id < 2 || *id == son);
        stored.people.get_mut(&son).unwrap().genes = Some(old.pack());
        let mut back = Family::from(stored);
        let new = back.genes(son);
        assert!(back.people[&son].person.get(gone).is_finite());
        for ((locus, a), b) in genome::LOCI.iter().zip(&genes.pairs).zip(&new.pairs) {
            for (x, y) in a.iter().zip(b) {
                for (k, s) in locus.sliders.iter().enumerate().filter(|(_, s)| **s != gone && **s != Slider::JawWidth) {
                    assert!((x.values[k] - y.values[k]).abs() < 0.03 && x.from == y.from, "{s:?}");
                }
            }
        }
        // Испорченная строка не ломает семью: гены находятся по внешности.
        let text = serde_json::to_string(&family).unwrap();
        let mut back: Family = serde_json::from_str(&text.replace("\"genes\":\"", "\"genes\":\"@")).unwrap();
        assert_eq!(back.genes(son).pairs.len(), genome::LOCI.len());
        // А испорченный человек пропадает вместе со связями, но не тянет за собой остальных.
        let first = code::encode(&family.people[&0].person);
        let back: Family = serde_json::from_str(&text.replace(&first, "GF1.@@")).unwrap();
        assert!(!back.people.contains_key(&0) && back.people[&1].partner.is_none() && back.people[&son].parents.is_none());
    }

    #[test]
    fn likeness_finds_the_ancestor_whose_copies_are_seen() {
        let mut random = Random::new(11);
        let mut close = 0;
        let mut all = 0;
        for _ in 0..40 {
            let mut family = couple(&mut random);
            let kid = family.born(0, 1, 30.0, &mut random).unwrap()[0];
            let list = family.likeness(kid);
            assert_eq!(list.len(), genome::SEEN.len());
            assert!(family.likeness(0).is_empty());
            all += list.len();
            close += list.iter().filter(|l| l.1 != Likeness::Own).count();
        }
        let share = close as f32 / all as f32;
        assert!((0.35..0.95).contains(&share), "понятно, в кого черта, в {share:.2} случаев");
        // На кого похожи случайно, того не называем: все копии носа от матери, и отец ни при чём, даже если носы у них одинаковые.
        let mut family = couple(&mut random);
        let kid = family.born(0, 1, 30.0, &mut random).unwrap()[0];
        let father = family.people[&1].person.clone();
        let r = family.people.get_mut(&kid).unwrap();
        r.genes.as_mut().unwrap().pairs.iter_mut().zip(genome::LOCI.iter()).filter(|(_, l)| l.part == Part::Nose).for_each(|(p, _)| p[1].from = 0);
        Part::Nose.sliders().for_each(|s| r.person.set(s, father.get(s)));
        let nose = family.likeness(kid).into_iter().find(|l| l.0 == Part::Nose).unwrap().1;
        assert!(!matches!(nose, Likeness::Copy(1) | Likeness::Close(1)), "{nose:?}");
        // У детей двух народов почти всё посередине.
        let mut family = Family::default();
        for (sex, people) in [(Sex::Female, [1.0, 0.0, 0.0]), (Sex::Male, EUROPEAN)] {
            let p = person(&mut random, sex, people);
            family.settle(p);
        }
        let kid = family.born(0, 1, 30.0, &mut random).unwrap()[0];
        let list = family.likeness(kid);
        assert!(list.iter().filter(|l| l.1 == Likeness::Between).count() >= 6, "{list:?}");
        // Близнец отца с другой женой: нос, снятый с деда целиком, узнаётся сразу.
        let mut family = couple(&mut random);
        let mut twin = family.people[&1].person.clone();
        twin.name = "Копия".into();
        let kid = family.born(0, 1, 30.0, &mut random).unwrap()[0];
        let mut p = family.people[&kid].person.clone();
        Part::Nose.sliders().for_each(|s| p.set(s, twin.get(s)));
        family.people.get_mut(&kid).unwrap().person = p;
        let nose = family.likeness(kid).into_iter().find(|l| l.0 == Part::Nose).unwrap().1;
        assert!(matches!(nose, Likeness::Copy(1) | Likeness::Both), "{nose:?}");
    }
}
