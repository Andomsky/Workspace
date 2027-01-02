//! Семья для картинок: бабушки и дедушки, родители, дети. Печатает JSON, рисует инструменты/картинки.py.
//!
//! cargo run --release -p genofond-core --example family -- зерно [детей 6] [народы: бабушка деда и так далее, номера 0–2 через запятую] [редактор]
//! Со словом «редактор» печатает сохранение редактора с этой семьёй: его открывает инструменты/окно.cjs.

use genofond_core::random::Random;
use genofond_core::{Family, Person, Sex, names};

fn main() {
    let arg = |k: usize| std::env::args().nth(k);
    let seed = arg(1).and_then(|a| a.parse().ok()).unwrap_or(1);
    let count: usize = arg(2).and_then(|a| a.parse().ok()).unwrap_or(6);
    let peoples: Vec<usize> = arg(3).map_or(vec![2; 4], |a| a.split(',').filter_map(|k| k.parse().ok()).collect());
    let mut random = Random::new(seed);
    let mut family = Family::default();
    for (k, people) in peoples.iter().enumerate() {
        let sex = if k % 2 == 0 { Sex::Female } else { Sex::Male };
        let ancestry = std::array::from_fn(|i| (i == *people) as u8 as f32);
        let person = loop {
            let p = random.settler(ancestry);
            if p.sex == sex { break Person { age: 34.0, name: names::pick(ancestry, sex, &[], &mut random).into(), ..p }; }
        };
        family.settle(person);
    }
    let mut child = |family: &mut Family, a: u32, b: u32, sex: Option<Sex>| loop {
        let kids = family.born(a, b, 26.0, &mut random).expect("пара подходит");
        if sex.is_none_or(|s| family.people[&kids[0]].person.sex == s) { return kids[0]; }
        kids.into_iter().for_each(|k| { family.remove(k); });
    };
    let (mother, father) = (child(&mut family, 0, 1, Some(Sex::Female)), child(&mut family, 2, 3, Some(Sex::Male)));
    for _ in 0..count {
        child(&mut family, mother, father, None);
    }
    if arg(4).is_some() {
        let open = *family.people.last_key_value().unwrap().0;
        println!("{}", serde_json::json!({ "person": family.people[&open].person, "family": family, "open": open, "developer": true, "alive": false }));
        return;
    }
    println!("{}", serde_json::to_string(&family.people.values().map(|r| &r.person).collect::<Vec<_>>()).unwrap());
}
