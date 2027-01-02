//! Удача: черта персонажа для любых ситуаций, где сравнивают двоих. Каждый бросает D20 и прибавляет модификатор, побеждает больший
//! итог. Описание и шкалу дал владелец, расчёт в `расчёты/удача.py`.

use crate::random::Random;

/// Обычная удача: модификатор 0.
pub const USUAL: i32 = 10;

/// Модификатор по удаче. За пределами 0–20, куда заводят только баффы, шаг вдвое больше.
pub fn modifier(luck: i32) -> i32 {
    match luck {
        ..=-5 => -3 - (-5 - luck) / 8,
        -4..=3 => -2,
        4..=7 => -1,
        8..=12 => 0,
        13..=16 => 1,
        17..=24 => 2,
        _ => 3 + (luck - 25) / 8,
    }
}

/// Удача при рождении: случайная, от родителей не зависит.
pub fn at_birth(random: &mut Random) -> i32 {
    (random.next() % 21) as i32
}

fn d20(random: &mut Random) -> i32 {
    (random.next() % 20) as i32 + 1
}

/// Спор, который уже состоялся: что выпало каждому на кубике и победил ли первый. Удача к числам ещё не прибавлена.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Roll {
    pub first: i32,
    pub second: i32,
    pub won: bool,
}

/// Кто сильнее: 1 первый, −1 второй, 0 ничья. Чистая 20 побеждает всегда, чистая 1 всегда проигрывает.
fn compare(a: i32, b: i32, lead: i32) -> i32 {
    match (a, b) {
        (20, 20) | (1, 1) => 0,
        (20, _) | (_, 1) => 1,
        (_, 20) | (1, _) => -1,
        _ => (a - b + lead).signum(),
    }
}

/// Спор двоих с такой удачей. Ничьи перебрасываются.
pub fn duel(first: i32, second: i32, random: &mut Random) -> Roll {
    let lead = modifier(first) - modifier(second);
    loop {
        let (a, b) = (d20(random), d20(random));
        match compare(a, b, lead) {
            0 => continue,
            won => return Roll { first: a, second: b, won: won > 0 },
        }
    }
}

/// Второй бросок проигравшего: он берёт лучший из двух кубиков, но при ничьей ничего не меняется.
pub fn comeback(loser: i32, winner: i32, random: &mut Random) -> Roll {
    let (best, other) = (d20(random).max(d20(random)), d20(random));
    Roll { first: best, second: other, won: compare(best, other, modifier(loser) - modifier(winner)) > 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scale_is_the_one_the_owner_approved() {
        let expected = [(-13, -4), (-12, -3), (-5, -3), (-4, -2), (0, -2), (3, -2), (4, -1), (7, -1), (8, 0), (12, 0), (13, 1), (16, 1), (17, 2), (20, 2), (24, 2), (25, 3), (32, 3), (33, 4)];
        for (luck, m) in expected {
            assert_eq!(modifier(luck), m, "удача {luck}");
        }
    }

    #[test]
    fn luck_helps_but_never_decides_everything() {
        let mut random = Random::new(1);
        let mut share = |a, b| (0..40_000).filter(|_| duel(a, b, &mut random).won).count() as f32 / 40_000.0;
        assert!((share(10, 10) - 0.50).abs() < 0.01);
        assert!((share(18, 5) - 0.63).abs() < 0.015, "удача 18 против 5 побеждает в 63% споров");
        let most = share(200, -200);
        assert!((0.88..0.93).contains(&most), "и с огромным баффом не всегда: {most}");
    }
}
