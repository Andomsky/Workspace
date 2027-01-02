//! Деревня через поколения: остаётся ли народ собой.
//!
//! cargo run --release -p genofond-core --example village -- [жителей 1200] [поколений 30] [народ 2] [зерно 11]

use genofond_core::{Village, random::Random};

fn main() {
    let arg = |k: usize, usual: usize| std::env::args().nth(k).and_then(|a| a.parse().ok()).unwrap_or(usual);
    let (count, generations, people, seed) = (arg(1, 1200), arg(2, 30), arg(3, 2), arg(4, 11));
    let mut random = Random::new(seed as u64);
    let started = std::time::Instant::now();
    let mut village = Village::settle(count, std::array::from_fn(|k| (k == people) as u8 as f32), &mut random);
    for generation in 0..=generations {
        if generation > 0 {
            village.next(&mut random);
        }
        if ![0, 1, 3, 10, generations].contains(&generation) {
            continue;
        }
        let now = &village.history[generation];
        println!("поколение {generation}: рост {:.0}±{:.0} и {:.0}±{:.0} см", now.height[0].0, now.height[0].1, now.height[1].0, now.height[1].1);
        for row in &now.rows {
            println!("   {:12} {}", row.name, row.shares.iter().map(|(k, v)| format!("{k} {:.0}%", v * 100.0)).collect::<Vec<_>>().join(", "));
        }
        println!("   {:12} {}", "Редкое", now.rare.iter().map(|(k, v)| format!("{k} {:.1}%", v * 100.0)).collect::<Vec<_>>().join(", "));
    }
    println!("всё за {:.1} с", started.elapsed().as_secs_f32());
}
