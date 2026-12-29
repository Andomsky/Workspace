//! ВРЕМЕННО: все точки кожи и суставы в стойке, для замеров в Python. Аргументы: пол возраст вес мускулы рост поза(0/1).
use genofond_core::{Person, Sex}; use genofond_engine::{Model, Shape, pose, Motion}; use glam::Vec3;
use std::io::Write;
fn main() { let model = Model::load(); let out = std::env::args().nth(1).unwrap(); 
  for spec in std::env::args().skip(2) { let a: Vec<f32> = spec.split(',').map(|x| x.parse().unwrap()).collect();
    let p = Person { sex: if a[0] == 0.0 { Sex::Male } else { Sex::Female }, age: a[1], weight: a[2], muscle: a[3], ancestry: [0.0, 0.0, 1.0], ..Default::default() };
    let s = Shape::new(&model, &p); let motion = Motion { stoop: pose::stoop(&p), undressed: true, ..Default::default() }; let bones = pose::bones(&model, &s, motion);
    let posed = a[5] > 0.5; let calm = s.flesh.placed(&model, &s, &bones, &Default::default());
    let mut f = std::io::BufWriter::new(std::fs::File::create(format!("{out}_{}.txt", spec.replace(',', "_"))).unwrap());
    writeln!(f, "scale 1 {} {}", s.height_cm, s.weight_kg).unwrap();
    for (b, bone) in model.bones.iter().enumerate() { let at = |e: usize| { let q = s.points[model.joints + 2 * b + e]; if posed { bones[b].transform_point3(q) } else { q } }; let (h, t) = (at(0), at(1)); writeln!(f, "bone {} {} {} {} {} {} {}", bone.name, h.x, h.y, h.z, t.x, t.y, t.z).unwrap(); }
    let r = model.part("skin"); let tris = &model.triangles[r.start as usize..r.end as usize]; let top = *tris.iter().max().unwrap() as usize;
    for i in 0..=top { let q = if posed { let m = s.matrix(&model, &bones, i); calm.place(s.soft[i], false, m.transform_point3(s.points[i]), Vec3::Y).0 } else { s.points[i] }; writeln!(f, "v {} {} {} {}", q.x, q.y, q.z, model.bone[i].iter().zip(model.weight[i]).map(|(b, w)| format!("{b}:{w}")).collect::<Vec<_>>().join(" ")).unwrap(); }
    for i in 0..=top { let q = model.rest[i]; writeln!(f, "r {} {} {} {}", q.x, q.y, q.z, s.normals[i].y).unwrap(); }
    for t in tris.chunks_exact(3) { writeln!(f, "f {} {} {}", t[0], t[1], t[2]).unwrap(); } } }
