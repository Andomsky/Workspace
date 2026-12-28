//! Сколько времени занимает пересчёт человека после движения ползунка.
//!
//! cargo run --release -p genofond-engine --example speed

use genofond_core::{Balding, Person, Slider, random::Random};
use genofond_engine::{Model, Shape, roots::Baldness};
use std::time::Instant;

fn main() {
    let start = Instant::now();
    let model = Model::load();
    println!("чтение модели: {:.0} мс", start.elapsed().as_secs_f64() * 1e3);
    let mut random = Random::new(1);
    let people: Vec<Person> = (0..60).map(|_| random.person()).collect();
    for age in [25.0, 80.0] {
        let start = Instant::now();
        let shapes: Vec<Shape> = people.iter().map(|p| Shape::new(&model, &Person { age, ..p.clone() })).collect();
        let body = start.elapsed().as_secs_f64() * 1e3 / people.len() as f64;
        let start = Instant::now();
        for (p, s) in people.iter().zip(&shapes) {
            if let Some(cut) = model.salon.hair.get(&p.hairstyle) {
                std::hint::black_box(s.hair(&model, &model.salon.weave(cut, &model.rest, p.get(Slider::HairCurl) / 100.0, Baldness(Balding::of(&Person { age, ..p.clone() }))), 0.0));
            }
        }
        println!("{age:.0} лет: тело {body:.2} мс, причёска с нуля {:.2} мс", start.elapsed().as_secs_f64() * 1e3 / people.len() as f64);
    }
    // Самые тяжёлые причёски: сколько в них треугольников и сколько времени они собираются.
    for curl in [0.0, 1.0] {
        let mut all: Vec<(usize, f64, &String)> = model.salon.hair.iter().chain(&model.salon.beards).chain(&model.salon.moustaches).map(|(name, cut)| {
            let start = Instant::now();
            let hair = model.salon.weave(cut, &model.rest, curl, Baldness::default());
            (hair.triangles.len() / 3, start.elapsed().as_secs_f64() * 1e3, name)
        }).collect();
        all.sort_by(|a, b| b.0.cmp(&a.0));
        println!("завиток {curl}: в среднем {} треугольников", all.iter().map(|a| a.0).sum::<usize>() / all.len());
        for (triangles, ms, name) in &all[..6] {
            println!("  {name}: {triangles} треугольников, {ms:.1} мс");
        }
    }
}
