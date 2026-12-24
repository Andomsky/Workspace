//! Код персонажа: короткая строка, которую можно скопировать и отправить другому.

use crate::person::{MAX_AGE, Person};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};

const PREFIX: &str = "GF1.";

pub fn encode(person: &Person) -> String {
    let json = serde_json::to_vec(person).expect("персонаж состоит из простых значений");
    format!("{PREFIX}{}", URL_SAFE_NO_PAD.encode(miniz_oxide::deflate::compress_to_vec(&json, 10)))
}

pub fn decode(text: &str) -> Result<Person, String> {
    let text: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let body = text.strip_prefix(PREFIX).ok_or("Код должен начинаться с GF1.")?;
    let packed = URL_SAFE_NO_PAD.decode(body).map_err(|_| "Код повреждён: скопируйте его целиком.")?;
    let json = miniz_oxide::inflate::decompress_to_vec_with_limit(&packed, 1 << 20)
        .map_err(|_| "Код повреждён: скопируйте его целиком.")?;
    let mut person: Person = serde_json::from_slice(&json).map_err(|e| format!("Код не читается: {e}"))?;
    person.age = person.age.clamp(1.0, MAX_AGE);
    person.weight = person.weight.clamp(0.0, 100.0);
    person.muscle = person.muscle.clamp(0.0, 100.0);
    let sum: f32 = person.ancestry.iter().map(|a| a.max(0.0)).sum();
    person.ancestry = if sum > 1e-3 { person.ancestry.map(|a| a.max(0.0) / sum) } else { [0.0, 0.0, 1.0] };
    Ok(person)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::random::Random;

    #[test]
    fn code_restores_the_same_person() {
        let mut random = Random::new(7);
        for _ in 0..50 {
            let p = random.person();
            let code = encode(&p);
            let q = decode(&format!(" {}\n{} ", &code[..20], &code[20..])).unwrap();
            assert!(p.differences(&q).is_empty());
            assert!(p.values.iter().zip(q.values).all(|(a, b)| (a - b).abs() <= 0.051));
            assert_eq!((p.sex, &p.hairstyle), (q.sex, &q.hairstyle));
        }
    }

    #[test]
    fn broken_codes_give_errors_not_panics() {
        for bad in ["", "GF1.", "GF1.@@@", "hello", "GF1.AAAA", &encode(&Person::default())[..30]] {
            assert!(decode(bad).is_err(), "{bad}");
        }
    }
}
