//! Как растёт лицо: размеры в миллиметрах и доля взрослого размера в разном возрасте.
//! Сверяем с замерами Фаркаша из KNOWLEDGE.md.
//!
//! cargo run --release -p genofond-engine --example ages

use genofond_core::{Person, Sex, Slider, random::Random};
use genofond_engine::{Model, Shape};
use glam::Vec3;

fn main() {
    let model = std::env::var("GENOFOND_MODEL").map_or_else(|_| Model::load(), |file| Model::read(&std::fs::read(file).unwrap()));
    let skin: Vec<usize> = { let r = model.part("skin"); let mut v: Vec<usize> = model.triangles[r.start as usize..r.end as usize].iter().map(|i| *i as usize).collect(); v.sort(); v.dedup(); v };
    let at = |p: [f32; 3]| *skin.iter().min_by(|a, b| model.rest[**a].distance_squared(p.into()).total_cmp(&model.rest[**b].distance_squared(p.into()))).unwrap();
    let ears: Vec<usize> = skin.iter().copied().filter(|&i| model.masks[i][2] > 150 && model.rest[i].x > 0.0).collect();
    let [n, sn, gn, en, ex, al, ch, zy, go, ft, crown, back, front, stomion, prn, brow, eu] = [
        [0.0, 7.39, 1.41], [0.0, 6.93, 1.50], [0.0, 6.30, 1.25], [0.145, 7.36, 1.28], [0.445, 7.375, 1.12], [0.17, 7.00, 1.38], [0.215, 6.75, 1.36],
        [0.70, 7.12, 0.70], [0.62, 6.52, 0.45], [0.60, 7.62, 0.95], [0.0, 8.45, 0.50], [0.0, 7.75, -0.52], [0.0, 7.75, 1.36], [0.0, 6.73, 1.44], [0.0, 7.02, 1.59], [0.25, 7.58, 1.34], [0.75, 7.85, 0.35]].map(at);
    // Норма: доля взрослого размера в год и в пять лет. 0: числа нет.
    type Ruler<'a> = Box<dyn Fn(&[Vec3]) -> f32 + 'a>;
    let size = |a: usize, b: usize, k: usize| -> Ruler { Box::new(move |p: &[Vec3]| (p[a] - p[b])[k].abs() * 100.0) };
    let wide = |a: usize| -> Ruler { Box::new(move |p: &[Vec3]| p[a].x.abs() * 200.0) };
    let ears = &ears;
    let span = |k: usize| -> Ruler { Box::new(move |p: &[Vec3]| { let v = ears.iter().map(|i| p[*i][k]); (v.clone().fold(f32::MIN, f32::max) - v.fold(f32::MAX, f32::min)) * 100.0 }) };
    let rows: Vec<(&str, f32, f32, Ruler)> = vec![
        ("обхват головы (оценка)", 0.875, 0.93, Box::new(move |p: &[Vec3]| { let (a, b): (f32, f32) = (p[eu].x.abs() * 100.0, (p[front] - p[back]).length() * 50.0); std::f32::consts::PI * (3.0 * (a + b) - ((3.0 * a + b) * (a + 3.0 * b)).sqrt()) })),
        ("ширина головы", 0.88, 0.95, wide(eu)),
        ("длина головы", 0.86, 0.94, size(front, back, 2)),
        ("переносица-подбородок", 0.66, 0.83, size(n, gn, 1)),
        ("нижняя треть: нос-подбородок", 0.666, 0.84, size(sn, gn, 1)),
        ("ширина скул", 0.80, 0.90, wide(zy)),
        ("ширина челюсти", 0.802, 0.90, wide(go)),
        ("между глазами внутри", 0.841, 0.93, wide(en)),
        ("между глазами снаружи", 0.859, 0.90, wide(ex)),
        ("глазная щель", 0.75, 0.86, size(ex, en, 0)),
        ("высота носа", 0.62, 0.80, size(n, sn, 1)),
        ("ширина носа", 0.795, 0.87, wide(al)),
        ("вылет носа", 0.60, 0.76, size(prn, sn, 2)),
        ("рот", 0.68, 0.83, wide(ch)),
        ("верхняя губа с кожей", 0.803, 0.91, size(sn, stomion, 1)),
        ("темя-переносица", 0.90, 0.96, size(crown, n, 1)),
        ("бровь-глаз", 0.0, 0.0, size(brow, en, 1)),
        ("лоб", 0.0, 0.0, wide(ft)),
        ("ухо длина", 0.764, 0.88, span(1)),
        ("ухо ширина", 0.935, 0.97, span(2)),
    ];
    let ages = [1.0, 3.0, 5.0, 9.0, 13.0, 16.0, 25.0];
    for sex in [Sex::Male, Sex::Female] {
        println!("\n{sex:?}: доля взрослого размера\n{:<30}{}  взрослый, мм | норма в 1 и 5 лет", "", ages.map(|a| format!("{a:>7.0}")).concat());
        let shapes = ages.map(|age| Shape::new(&model, &Person { sex, age, ancestry: [0.0, 0.0, 1.0], ..Default::default() }).points);
        for (name, one, five, ruler) in &rows {
            let v = shapes.each_ref().map(|s| ruler(s));
            println!("{name:<30}{}  {:>6.1}        | {:.2} {:.2}", v.map(|x| format!("{:>7.2}", x / v[6])).concat(), v[6], one, five);
        }
    }

    // Наклон глаз в градусах: у одного человека он должен быть один на всю жизнь.
    println!("\nНаклон глаз, градусы\n{:<30}{}", "", ages.map(|a| format!("{a:>7.0}")).concat());
    let (inner, outer) = model.seams.eye_corners();
    let tilt = |p: &Person| { let v = Shape::new(&model, p).points; let d = v[outer] - v[inner]; d.y.atan2(d.x).to_degrees() };
    for (sex, sex_name) in [(Sex::Male, "м"), (Sex::Female, "ж")] {
        for (k, people) in ["негроиды", "монголоиды", "европеоиды"].into_iter().enumerate() {
            for value in [5.0, 50.0, 95.0] {
                let angles = ages.map(|age| {
                    let mut p = Person { sex, age, ancestry: std::array::from_fn(|i| (i == k) as u8 as f32), ..Default::default() };
                    p.set(Slider::EyeTilt, value);
                    tilt(&p)
                });
                println!("{:<30}{}", format!("{people} {sex_name}, ползунок {value:.0}"), angles.map(|a| format!("{a:>7.1}")).concat());
            }
        }
    }
    let mut worst: Vec<(f32, u64)> = (0..60).map(|seed| {
        let p = Random::new(seed).person();
        let all = ages.map(|age| tilt(&Person { age, ..p.clone() }));
        (all.iter().map(|a| (a - all[6]).abs()).fold(0.0, f32::max), seed)
    }).collect();
    worst.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("случайные люди: в среднем угол уходит на {:.1}, хуже всего {:?}", worst.iter().map(|w| w.0).sum::<f32>() / 60.0, &worst[..4]);
}
