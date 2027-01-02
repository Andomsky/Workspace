//! Нет ли у генов любимой стороны: сдвигаются ли средние за 30 поколений в одну сторону у 32 деревень по 300 человек. Одна деревня гуляет
//! далеко, это случай, а все вместе должны остаться на месте: сдвиг меньше трёх ошибок.
//!
//! cargo run --release -p genofond-core --example bias -- [народ 2]

use genofond_core::{Slider, Village, random::Random};
fn main() {
    let watched = [Slider::Height, Slider::NoseBridge, Slider::NoseWidth, Slider::EyeTilt, Slider::JawWidth, Slider::LipFullness, Slider::Shoulders, Slider::SkinTone, Slider::HairDark, Slider::HairRed, Slider::EyeDark, Slider::EyeGreen, Slider::Stoop, Slider::Balding, Slider::HairCurl, Slider::FatGain, Slider::EarSize, Slider::Freckles];
    let folk: usize = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(2);
    let seeds = 32u64;
    let all: Vec<Vec<(f32, f32)>> = std::thread::scope(|scope| {
        let runs: Vec<_> = (0..4).map(|t| scope.spawn(move || (0..seeds / 4).map(|k| {
            let mut random = Random::new(100 + 4 * k + t);
            let mut v = Village::settle(300, std::array::from_fn(|i| (i == folk) as u8 as f32), &mut random);
            let mean = |v: &Village, s: Slider| v.people().map(|p| p.get(s)).sum::<f32>() / v.people().count() as f32;
            let first: Vec<f32> = watched.iter().map(|s| mean(&v, *s)).collect();
            (0..30).for_each(|_| v.next(&mut random));
            watched.iter().zip(first).map(|(s, f)| (f, mean(&v, *s) - f)).collect::<Vec<_>>()
        }).collect::<Vec<_>>())).collect();
        runs.into_iter().flat_map(|r| r.join().unwrap()).collect()
    });
    for (k, s) in watched.iter().enumerate() {
        let d: Vec<f32> = all.iter().map(|r| r[k].1).collect();
        let m = d.iter().sum::<f32>() / d.len() as f32;
        let sd = (d.iter().map(|x| (x - m).powi(2)).sum::<f32>() / (d.len() - 1) as f32).sqrt();
        println!("{:14} было {:5.1}, в среднем сдвиг {:+5.2}, гуляет на {:4.2}, в ошибках {:+4.1}", s.info().id, all.iter().map(|r| r[k].0).sum::<f32>() / all.len() as f32, m, sd, m / (sd / (d.len() as f32).sqrt()));
    }
}
