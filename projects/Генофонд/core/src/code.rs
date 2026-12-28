//! Код персонажа: короткая строка, которую можно скопировать и отправить другому.

use crate::person::{MAX_AGE, MAX_MOLES, MAX_UNSHAVEN, Person};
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
    person.unshaven = person.unshaven.clamp(0.0, MAX_UNSHAVEN);
    person.weight = person.weight.clamp(0.0, 100.0);
    person.muscle = person.muscle.clamp(0.0, 100.0);
    person.ancestry = shares(person.ancestry);
    person.bases.retain(|part, _| part.has_base());
    person.bases.values_mut().for_each(|b| *b = shares(*b));
    person.moles.truncate(MAX_MOLES);
    person.moles.retain(|m| m.at.iter().all(|v| v.is_finite() && v.abs() < 12.0) && m.size.is_finite());
    person.moles.iter_mut().for_each(|m| m.size = m.size.clamp(0.5, 12.0));
    Ok(person)
}

/// Доли из чужого кода могут быть любыми: приводим их к сумме 1.
fn shares(v: [f32; 3]) -> [f32; 3] {
    let v = v.map(|a| if a.is_finite() { a.max(0.0) } else { 0.0 });
    let sum: f32 = v.iter().sum();
    if sum > 1e-3 { v.map(|a| a / sum) } else { [0.0, 0.0, 1.0] }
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
