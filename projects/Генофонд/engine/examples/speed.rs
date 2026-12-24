//! Сколько времени занимает пересчёт человека после движения ползунка.
//!
//! cargo run --release -p genofond-engine --example speed

use genofond_core::{Person, random::Random};
use genofond_engine::{Model, Shape};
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
            std::hint::black_box(s.hair(&model, &model.hair[&p.hairstyle], 0.0));
        }
        println!("{age:.0} лет: тело {body:.2} мс, причёска {:.2} мс", start.elapsed().as_secs_f64() * 1e3 / people.len() as f64);
    }
}
