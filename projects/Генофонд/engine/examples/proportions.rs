//! Пропорции тела против живых людей (ANSUR II, 6068 взрослых): каждая мера и всё тело вместе.
//!
//! cargo run --release -p genofond-engine --example proportions -- жители 300 | края 300 [0.35] | лист люди.json
//! «края» ставит эту долю ползунков тела на край как попало. В листе список людей, как `person` у snapshot. GENOFOND_MODEL берёт другую модель.

use genofond_core::{Person, Sex, Slider, random::Random};
use genofond_engine::{model::Model, tape::{self, MEASURES, Odd, Table}};
use std::sync::{Mutex, atomic::{AtomicUsize, Ordering}};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let model = std::env::var("GENOFOND_MODEL").map_or_else(|_| Model::load(), |f| Model::read(&std::fs::read(f).unwrap()));
    let table = Table::load();
    let count: u64 = args.get(2).and_then(|a| a.parse().ok()).unwrap_or(300);
    let people: Vec<(String, Person)> = match args.get(1).map_or("жители", |a| a.as_str()) {
        "лист" => serde_json::from_slice::<Vec<Person>>(&std::fs::read(&args[2]).unwrap()).unwrap().into_iter().enumerate().map(|(i, p)| (i.to_string(), p)).collect(),
        "края" => (0..count).map(|seed| {
            let mut dice = Random::new(seed);
            let part = args.get(3).and_then(|a| a.parse().ok()).unwrap_or(0.35);
            let mut p = Person { sex: if seed % 2 == 0 { Sex::Male } else { Sex::Female }, age: 28.0, weight: dice.range(30.0, 58.0), muscle: 45.0, ..Default::default() };
            p.ancestry = std::array::from_fn(|k| (k as u64 == seed / 2 % 3) as u8 as f32);
            let set: Vec<(Slider, f32)> = Slider::ALL.into_iter().filter(|s| tape::body(*s)).filter_map(|s| (dice.range(0.0, 1.0) < part).then(|| (s, if dice.next() % 2 == 0 { 0.0 } else { 100.0 }))).collect();
            set.iter().for_each(|(s, v)| p.set(*s, *v));
            (format!("{seed} {}", set.iter().map(|(s, v)| format!("{}={v}", s.info().id)).collect::<Vec<_>>().join(",")), p)
        }).collect(),
        _ => (0..count * 4).map(|seed| (seed.to_string(), Random::new(seed).person())).filter(|(_, p)| (20.0..55.0).contains(&p.age)).take(count as usize).collect(),
    };
    let (next, out) = (AtomicUsize::new(0), Mutex::new(vec![]));
    std::thread::scope(|s| for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
        s.spawn(|| while let Some((i, (_, p))) = { let i = next.fetch_add(1, Ordering::Relaxed); people.get(i).map(|t| (i, t)) } {
            let odd = tape::odd(&model, &table, p);
            out.lock().unwrap().push((i, odd));
        });
    });
    let mut out: Vec<(usize, Odd)> = out.into_inner().unwrap();
    out.sort_by(|a, b| b.1.whole.total_cmp(&a.1.whole));
    let share = |k: f32| out[((1.0 - k) * (out.len() - 1) as f32) as usize].1.whole;
    println!("Далеко от среднего человека: половина {:.1}, 90% {:.1}, 99% {:.1}, дальше всех {:.1}. У живых мужчин {:?}, у женщин {:?}", share(0.5), share(0.9), share(0.99), share(1.0), table.male.far, table.female.far);
    println!("Разброс каждой меры, у живых 1: {}", (0..MEASURES.len()).map(|k| format!("{} {:.2}", MEASURES[k], (out.iter().map(|o| o.1.each[k].powi(2)).sum::<f32>() / out.len() as f32).sqrt())).collect::<Vec<_>>().join(", "));
    for (i, odd) in out.iter().take(if args.get(1).is_some_and(|a| a == "лист") { 99 } else { 10 }) {
        let (name, p) = &people[*i];
        let mut each: Vec<(usize, f32)> = odd.each.iter().copied().enumerate().collect();
        each.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
        println!("{:.1} {:?} {name}\n      {}", odd.whole, p.sex, each.iter().take(8).map(|(k, z)| format!("{} {z:+.1}", MEASURES[*k])).collect::<Vec<_>>().join(", "));
    }
}
