//! Корявость ползунков: крутит их на краях по одному и парами и меряет, насколько резче обычного ломается кожа.
//!
//! cargo run --release -p genofond-engine --example pairs -- тело | лицо | случайные 1200 [первое зерно]
//! ЧАСТЬ=shorts, top, shirt, skirt или trousers меряет одежду вместо кожи. GENOFOND_MODEL=файл берёт другую модель.
//! Тело стоит: в позе с разведёнными руками его никто не видит. Все пары тела занимают около минуты, лица две.

use genofond_core::{Group, Person, Sex, Slider, random::Random};
use genofond_engine::{model::Model, pose::{self, Motion}, shape::Shape};
use glam::Vec3;
use std::collections::HashMap;
use std::sync::{Mutex, atomic::{AtomicUsize, Ordering}};

/// Ребро сетки, два треугольника при нём и его место на нейтральном теле.
struct Seam {
    ends: [usize; 2],
    tops: [usize; 2],
    at: Vec3,
}

type Set = Vec<(Slider, f32)>;

/// Излом кожи на ребре, в градусах.
fn bend(p: &[Vec3], s: &Seam) -> f32 {
    let ([a, b], [c, d]) = (s.ends.map(|i| p[i]), s.tops.map(|i| p[i]));
    let (n, m) = ((b - a).cross(c - a).normalize_or_zero(), (d - a).cross(b - a).normalize_or_zero());
    n.dot(m).clamp(-1.0, 1.0).acos().to_degrees()
}

/// Видно ли этот излом. Мелкие треугольники у век и губ складываются и у обычных людей, подмышку закрывает рука, а под бельём кожи
/// не видно никогда: взрослые его не снимают, а младше 18 лет белья нет вовсе.
fn seen(model: &Model, part: &str, seam: &Seam) -> bool {
    let at = seam.at;
    let [a, b] = seam.ends.map(|i| model.rest[i]);
    let high = seam.tops.map(|i| (b - a).cross(model.rest[i] - a).length() / (b - a).length());
    let small = high[0].min(high[1]) < if at.y > 6.2 { 0.020 } else { 0.05 };
    let inside = at.y > 6.2 && (model.masks[seam.ends[0]][2] > 60 || at.z < 0.2 && at.x.abs() < 0.2) || at.x.abs() > 4.6;
    let pit = (1.25..1.95).contains(&at.x.abs()) && (3.75..4.65).contains(&at.y) || (1.95..2.45).contains(&at.x.abs()) && (3.6..4.15).contains(&at.y);
    let under = part == "skin" && at.x.abs() < 2.4 && (-1.3..1.42).contains(&at.y);
    !(small || inside || pit || under)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let what = args.get(1).map_or("тело", |a| a.as_str());
    let (face, random) = (what == "лицо", what == "случайные");
    let model = std::env::var("GENOFOND_MODEL").map_or_else(|_| Model::load(), |f| Model::read(&std::fs::read(f).unwrap()));
    let part = std::env::var("ЧАСТЬ").unwrap_or("skin".into());
    let range = model.part(&part);
    let mut half: HashMap<(u16, u16), u16> = HashMap::new();
    for t in model.triangles[range.start as usize..range.end as usize].chunks_exact(3) {
        (0..3).for_each(|k| { half.insert((t[k], t[(k + 1) % 3]), t[(k + 2) % 3]); });
    }
    let seams: Vec<Seam> = half.iter().filter(|((a, b), _)| a < b).filter_map(|((a, b), c)| {
        let d = half.get(&(*b, *a))?;
        Some(Seam { ends: [*a as usize, *b as usize], tops: [*c as usize, *d as usize], at: (model.rest[*a as usize] + model.rest[*b as usize]) * 0.5 })
    }).filter(|s| (random || if face { s.at.y > 6.15 } else { (-7.0..6.3).contains(&s.at.y) }) && seen(&model, &part, s)).collect();

    let mut ids: Vec<usize> = seams.iter().flat_map(|s| [s.ends, s.tops].concat()).collect();
    ids.sort_unstable();
    ids.dedup();
    let stand = |p: &Person| -> Vec<Vec3> {
        let shape = Shape::new(&model, p);
        if face { return shape.points; }
        let bones = pose::bones(&model, &shape, Motion { undressed: true, ..Default::default() });
        let mut out = vec![Vec3::ZERO; shape.points.len()];
        ids.iter().for_each(|&i| out[i] = shape.stand(&model, &bones, i));
        out
    };
    let base = |sex: Sex| Person { sex, age: 27.0, ancestry: [0.0, 0.0, 1.0], weight: if face { 45.0 } else { 40.0 }, muscle: 45.0, ..Default::default() };
    let usual = [Sex::Female, Sex::Male].map(|sex| { let points = stand(&base(sex)); seams.iter().map(|s| bend(&points, s)).collect::<Vec<f32>>() });
    let keep: Vec<usize> = (0..seams.len()).filter(|&i| usual.iter().all(|u| u[i] < 55.0)).collect();
    // Самый резкий новый излом и его место.
    let worst = |p: &Person| -> (f32, Vec3) {
        let (points, own) = (stand(p), &usual[(p.sex == Sex::Male) as usize]);
        keep.iter().map(|&i| (bend(&points, &seams[i]) - own[i], seams[i].at)).fold((0.0, Vec3::ZERO), |m, v| if v.0 > m.0 { v } else { m })
    };

    let on_face = |s: &Slider| matches!(s.info().group, Group::Face | Group::Eyes | Group::Brows | Group::Nose | Group::Mouth);
    let on_body = |s: &Slider| matches!(s.info().group, Group::Body | Group::Fat | Group::Muscles) && *s != Slider::Height;
    let mut tasks: Vec<(Sex, Set)> = vec![];
    if random {
        let number = |k: usize, or: u64| args.get(k).map_or(or, |a| a.parse().unwrap());
        for seed in number(3, 0)..number(3, 0) + number(2, 1200) {
            let mut dice = Random::new(seed);
            let set = Slider::ALL.into_iter().filter(|s| on_face(s) || on_body(s)).filter_map(|s| { let k = dice.next() % 10; (k < 4).then_some((s, if k % 2 == 0 { 0.0 } else { 100.0 })) }).collect();
            tasks.push((if seed % 2 == 0 { Sex::Male } else { Sex::Female }, set));
        }
    } else {
        let ours: Vec<Slider> = Slider::ALL.into_iter().filter(|s| if face { on_face(s) } else { on_body(s) }).collect();
        // Глаза и рот друг друга не трогают: такие пары пропускаем.
        let near = |a: &Slider, b: &Slider| !face || a.info().group == b.info().group || [a, b].iter().any(|s| s.info().group == Group::Face);
        for sex in [Sex::Female, Sex::Male] {
            for (i, a) in ours.iter().enumerate() {
                for from in [0.0, 100.0] {
                    tasks.push((sex, vec![(*a, from)]));
                    tasks.extend(ours[i + 1..].iter().filter(|b| near(a, b)).flat_map(|b| [0.0, 100.0].map(|to| (sex, vec![(*a, from), (*b, to)]))));
                }
            }
        }
    }
    let (next, out) = (AtomicUsize::new(0), Mutex::new(vec![(0.0f32, Vec3::ZERO); tasks.len()]));
    std::thread::scope(|s| for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
        s.spawn(|| while let Some((i, (sex, set))) = { let i = next.fetch_add(1, Ordering::Relaxed); tasks.get(i).map(|t| (i, t)) } {
            let mut p = base(*sex);
            set.iter().for_each(|(s, v)| p.set(*s, *v));
            let found = worst(&p);
            out.lock().unwrap()[i] = found;
        });
    });
    let out = out.into_inner().unwrap();

    let name = |sex: Sex, set: &[(Slider, f32)]| format!("{sex:?} {}", set.iter().map(|(s, v)| format!("{}={v}", s.info().id)).collect::<Vec<_>>().join(","));
    let place = |at: Vec3| format!("({:.2}, {:.2}, {:.2})", at.x, at.y, at.z);
    let mut order: Vec<usize> = (0..tasks.len()).collect();
    order.sort_by(|a, b| out[*b].0.total_cmp(&out[*a].0));
    let share = |k: f32| out[order[((1.0 - k) * (order.len() - 1) as f32) as usize]].0;
    println!("{what}: проб {}, рёбер {}. Излом сверх обычного: у половины до {:.0}°, у 90% до {:.0}°, у 99% до {:.0}°, хуже всех {:.0}°", tasks.len(), keep.len(), share(0.5), share(0.9), share(0.99), share(1.0));
    if random {
        order.iter().take(12).for_each(|&i| println!("{:.0}° у {} {}", out[i].0, place(out[i].1), name(tasks[i].0, &tasks[i].1)));
        return;
    }
    let alone: HashMap<String, f32> = tasks.iter().zip(&out).filter(|(t, _)| t.1.len() == 1).map(|(t, o)| (name(t.0, &t.1), o.0)).collect();
    for (title, size, count) in [("По одному", 1, 14), ("Вдвоём", 2, 26)] {
        println!("{title}:");
        for &i in order.iter().filter(|i| tasks[**i].1.len() == size).take(count) {
            let (sex, set) = &tasks[i];
            let own = set.iter().map(|x| alone[&name(*sex, std::slice::from_ref(x))]).fold(0.0, f32::max);
            println!("{:.0}° у {} {}{}", out[i].0, place(out[i].1), name(*sex, set), if size == 2 { format!("  (один из них {own:.0}°)") } else { String::new() });
        }
    }
}
