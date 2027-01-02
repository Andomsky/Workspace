//! Деревня через поколения: остаётся ли народ собой, в кого дети и сколько редкого живёт скрыто.
//!
//! cargo run --release -p genofond-core --example village -- [жителей 1200] [поколений 30] [народ 2]

use genofond_core::random::Random;
use genofond_core::{Genome, Person, Sex, Slider, genes};
use std::collections::BTreeMap;

struct One {
    look: Person,
    genes: Genome,
    parents: Option<(usize, usize)>,
}

fn nose(p: &Person, all: &[genes::Gene]) -> String {
    let base = p.base(genofond_core::Part::Nose);
    let far = |g: &genes::Gene| genofond_core::Part::Nose.sliders().map(|s| (p.get(s) - g.values.get(s.info().id).copied().unwrap_or(50.0)).powi(2)).sum::<f32>();
    let fits = |g: &&genes::Gene| g.part == genofond_core::Part::Nose && g.base.is_none_or(|b| b.iter().zip(base).all(|(x, y)| *x < 0.5 || y > 0.5));
    all.iter().filter(fits).min_by(|a, b| far(a).total_cmp(&far(b))).map_or("смешанный".into(), |g| g.name.clone())
}

fn report(title: &str, people: &[One], all: &[genes::Gene]) {
    let n = people.len() as f32;
    let share = |f: &dyn Fn(&One) -> bool| 100.0 * people.iter().filter(|o| f(o)).count() as f32 / n;
    let stats = |s: Slider| {
        let mean = people.iter().map(|o| o.look.get(s)).sum::<f32>() / n;
        (mean, (people.iter().map(|o| (o.look.get(s) - mean).powi(2)).sum::<f32>() / n).sqrt())
    };
    let row: Vec<String> = [(Slider::NoseBridge, "спинка носа"), (Slider::NoseWidth, "ширина носа"), (Slider::EyeTilt, "наклон глаз"), (Slider::JawWidth, "челюсть"), (Slider::LipFullness, "губы"), (Slider::Height, "рост"),
        (Slider::SkinTone, "тон"), (Slider::HairDark, "волосы"), (Slider::EyeDark, "глаза")].map(|(s, name)| { let (m, d) = stats(s); format!("{name} {m:.0}±{d:.0}") }).to_vec();
    println!("{title}: {}", row.join(", "));
    println!("      рыжих {:.1}%, голубоглазых {:.0}%, веснушчатых {:.0}%, альбиносов {:.2}%, с витилиго {:.2}%, косят {:.1}%; скрытая рыжая копия у {:.0}%, сломанный ген меланина у {:.1}%",
        share(&|o| o.look.get(Slider::HairRed) > 60.0), share(&|o| o.look.get(Slider::EyeDark) < 35.0), share(&|o| o.look.get(Slider::Freckles) > 0.0), share(&|o| o.look.get(Slider::Albinism) > 0.0),
        share(&|o| o.look.get(Slider::Vitiligo) > 0.0), share(&|o| o.look.get(Slider::Squint) > 0.0), share(&|o| o.genes.pigment.0[3].contains(&2) && o.look.get(Slider::HairRed) < 60.0), share(&|o| o.genes.broken.iter().flatten().any(|b| *b)));
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    people.iter().for_each(|o| *kinds.entry(nose(&o.look, all)).or_default() += 1);
    let mut kinds: Vec<_> = kinds.into_iter().collect();
    kinds.sort_by_key(|k| std::cmp::Reverse(k.1));
    println!("      носы: {}", kinds.iter().map(|(k, c)| format!("{k} {:.0}%", 100.0 * *c as f32 / n)).collect::<Vec<_>>().join(", "));
}

fn main() {
    let arg = |k: usize, usual: usize| std::env::args().nth(k).and_then(|a| a.parse().ok()).unwrap_or(usual);
    let (count, generations, people) = (arg(1, 1200), arg(2, 30), arg(3, 2));
    let all = genes::builtin();
    let mut random = Random::new(11);
    let ancestry = std::array::from_fn(|k| (k == people) as u8 as f32);
    let started = std::time::Instant::now();
    let mut now: Vec<One> = (0..count).map(|i| {
        let look = random.settler(ancestry);
        One { genes: Genome::behind(&look, i as u32, &mut random), look, parents: None }
    }).collect();
    println!("гены первых {count} жителей найдены за {:.0} мс", started.elapsed().as_secs_f32() * 1000.0);
    report("первые жители", &now, &all);
    for g in 1..=generations {
        let by = |sex: Sex| -> Vec<usize> { (0..now.len()).filter(|i| now[*i].look.sex == sex).collect() };
        let (women, men) = (by(Sex::Female), by(Sex::Male));
        let next: Vec<One> = (0..count).map(|_| {
            let (m, f) = (*random.pick(&women), *random.pick(&men));
            let genes = Genome::child(&now[m].genes, [10, 10], &now[f].genes, [10, 10], &mut random);
            let sex = *random.pick(&[Sex::Female, Sex::Male]);
            One { look: genes.grow(sex, 30.0, &mut random), genes, parents: Some((m, f)) }
        }).collect();
        if [1, 3, 10, generations].contains(&g) {
            report(&format!("поколение {g}"), &next, &all);
            // В кого дети: связь ребёнка со средним родителей по каждому ползунку, с поправкой на пол.
            let link = |s: Slider| {
                let mean = |sex: Sex, of: &[One]| { let v: Vec<f32> = of.iter().filter(|o| o.look.sex == sex).map(|o| o.look.get(s)).collect(); v.iter().sum::<f32>() / v.len() as f32 };
                let (old, new) = ([mean(Sex::Female, &now), mean(Sex::Male, &now)], [mean(Sex::Female, &next), mean(Sex::Male, &next)]);
                let pairs: Vec<(f32, f32)> = next.iter().map(|o| { let (m, f) = o.parents.unwrap(); ((now[m].look.get(s) - old[0] + now[f].look.get(s) - old[1]) / 2.0, o.look.get(s) - new[(o.look.sex == Sex::Male) as usize]) }).collect();
                pairs.iter().map(|(a, b)| a * b).sum::<f32>() / pairs.iter().map(|(a, _)| a * a).sum::<f32>()
            };
            println!("      дети повторяют среднее родителей: нос {:.0}%, глаза {:.0}%, губы {:.0}%, рост {:.0}%, тон {:.0}%; нос как у матери или отца у {:.0}%", 100.0 * link(Slider::NoseBridge), 100.0 * link(Slider::EyeTilt),
                100.0 * link(Slider::LipFullness), 100.0 * link(Slider::Height), 100.0 * link(Slider::SkinTone),
                100.0 * next.iter().filter(|o| { let (m, f) = o.parents.unwrap(); let own = nose(&o.look, &all); own == nose(&now[m].look, &all) || own == nose(&now[f].look, &all) }).count() as f32 / count as f32);
        }
        now = next;
    }
    println!("всё за {:.1} с", started.elapsed().as_secs_f32());
}
