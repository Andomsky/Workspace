//! В кого черты: рождаем семьи из восьми чужих друг другу прабабушек и прадедушек и смотрим, на кого похож правнук.
//!
//! cargo run --release -p genofond-core --example whose -- [семей 120] [народ 2]

use genofond_core::family::{Family, Likeness};
use genofond_core::genome::LOCI;
use genofond_core::{Sex, random::Random};
use std::collections::BTreeMap;

fn main() {
    let arg = |k: usize, usual: usize| std::env::args().nth(k).and_then(|a| a.parse().ok()).unwrap_or(usual);
    let (count, people) = (arg(1, 120), arg(2, 2));
    let (mut whose, mut copies): (BTreeMap<&str, usize>, [usize; 2]) = Default::default();
    let mut all = 0;
    for seed in 0..count as u64 {
        let mut random = Random::new(seed);
        let mut family = Family::default();
        let own = |sex: Sex, random: &mut Random, family: &mut Family| loop {
            let p = random.settler(std::array::from_fn(|k| (k == people) as u8 as f32));
            if p.sex == sex { return family.settle(p); }
        };
        // Рождаем, пока не родится ребёнок нужного пола.
        let child = |a: u32, b: u32, sex: Option<Sex>, random: &mut Random, family: &mut Family| loop {
            let id = family.born(a, b, 30.0, random).unwrap()[0];
            if sex.is_none_or(|s| family.people[&id].person.sex == s) { return id; }
        };
        let elders: Vec<[u32; 2]> = (0..4).map(|_| [own(Sex::Female, &mut random, &mut family), own(Sex::Male, &mut random, &mut family)]).collect();
        let grand: Vec<u32> = elders.iter().enumerate().map(|(k, [m, f])| child(*m, *f, Some(if k % 2 == 0 { Sex::Female } else { Sex::Male }), &mut random, &mut family)).collect();
        let (mother, father) = (child(grand[0], grand[1], Some(Sex::Female), &mut random, &mut family), child(grand[2], grand[3], Some(Sex::Male), &mut random, &mut family));
        let me = child(mother, father, None, &mut random, &mut family);
        let near = family.ancestors(me);
        for (_, like) in family.likeness(me) {
            all += 1;
            *whose.entry(match like {
                Likeness::Both => "в обоих родителей",
                Likeness::Copy(a) | Likeness::Close(a) => match near[&a] { 1 => "в мать или отца", 2 => "в бабушку или дедушку", _ => "в прабабушку или прадедушку" },
                Likeness::Between => "среднее между родителями",
                Likeness::Own => "своё",
            }).or_default() += 1;
        }
        // Сколько копий досталось от прабабушек и прадедушек, которые у самого близкого предка были скрыты.
        let genes = family.genes(me);
        copies[0] += genes.pairs.len() * 2;
        copies[1] += LOCI.iter().zip(&genes.pairs).flat_map(|(_, p)| p).filter(|a| near.get(&a.from) == Some(&3)).count();
    }
    println!("{count} правнуков, по двенадцать черт у каждого");
    for (name, n) in &whose { println!("  {name:28} {:.1}%", 100.0 * *n as f32 / all as f32); }
    println!("копий, которые пришли от прабабушек и прадедушек: {:.0}%", 100.0 * copies[1] as f32 / copies[0] as f32);
}
