//! Длина шеи. Её меняет только ползунок «Длина шеи» (слова владельца, 30.12). «Черты пола», старость и горб её раньше трогали: у горбатых
//! голова запрокидывалась, и шея спереди вытягивалась почти в полтора раза.

use glam::Vec3;

/// Где меряем шею на нейтральном теле, низ и верх: спереди от ямки между ключицами до угла под подбородком, сбоку от трапеции до мочки
/// уха, сзади от седьмого позвонка до затылка.
const MARKS: [[[f32; 3]; 2]; 3] = [[[0.0, 5.42, 0.78], [0.0, 6.28, 0.80]], [[0.62, 5.88, 0.05], [0.62, 6.72, 0.40]], [[0.0, 6.05, -0.38], [0.0, 6.95, -0.42]]];
/// Сзади шея начинается выше, чем спереди: на столько ниже низ шеи на каждую единицу вперёд.
const LEANS: f32 = 0.545;

fn ramp(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub struct Neck {
    /// Точки кожи в этих местах.
    pub marks: [[u16; 2]; 3],
    /// Насколько точка едет с головой, когда шея становится длиннее: 0 на плечах, 1 на голове.
    up: Vec<f32>,
}

impl Neck {
    pub fn new(rest: &[Vec3], skin: &[u16]) -> Neck {
        let nearest = |at: [f32; 3]| *skin.iter().min_by(|a, b| rest[**a as usize].distance_squared(at.into()).total_cmp(&rest[**b as usize].distance_squared(at.into()))).expect("кожа есть");
        let [low, high] = MARKS[0];
        Neck {
            marks: MARKS.map(|pair| pair.map(nearest)),
            up: rest.iter().map(|p| ramp(0.0, 1.0, (p.y + LEANS * (p.z - low[2]) - low[1]) / (high[1] - low[1]))).collect(),
        }
    }

    /// На сколько верх шеи выше её низа, в среднем спереди, сбоку и сзади. Годится и для тела, и для формы, которая его двигает.
    pub fn long(&self, points: &[Vec3]) -> f32 {
        self.marks.iter().map(|[low, high]| points[*high as usize].y - points[*low as usize].y).sum::<f32>() / 3.0
    }

    /// Делает шею длиннее на `by`: голова поднимается вместе с верхом шеи.
    pub fn lengthen(&self, points: &mut [Vec3], by: f32) {
        points.iter_mut().zip(&self.up).for_each(|(p, up)| p.y += by * up);
    }
}

#[cfg(test)]
mod tests {
    use crate::model::Model;
    use crate::pose::{self, Motion};
    use crate::shape::Shape;
    use genofond_core::{Group, Person, Sex, Slider};

    /// Длина шеи у стоящего человека спереди, сбоку и сзади, в долях роста.
    fn sides(model: &Model, p: &Person) -> [f32; 3] {
        let shape = Shape::new(model, p);
        let bones = pose::bones(model, &shape, Motion { stoop: pose::stoop(p), ..Default::default() });
        let tall = shape.points.iter().map(|q| q.y).fold(0.0, f32::max) - shape.barefoot;
        model.neck.marks.map(|pair| { let [low, high] = pair.map(|i| shape.stand(model, &bones, i as usize)); low.distance(high) / tall })
    }

    fn model() -> Model {
        std::env::var("GENOFOND_MODEL").map_or_else(|_| Model::load(), |f| Model::read(&std::fs::read(f).unwrap()))
    }

    /// Слова владельца, 30.12: «Шея вне зависимости от изменения ползунков, кроме ползунка шеи, не должна меняться по длине», «у стариков,
    /// которые горбатятся, сильно удлиняется шея». Полнота шею не меняет, а прикрывает подбородком, поэтому жир здесь не крутим.
    #[test]
    fn only_its_own_slider_changes_the_neck() {
        let model = model();
        for sex in [Sex::Male, Sex::Female] {
            let person = |age| Person { sex, age, weight: 42.0, ..Default::default() };
            let usual = sides(&model, &person(30.0));
            let whole = |s: [f32; 3]| s.iter().sum::<f32>() / usual.iter().sum::<f32>();
            // С ростом шея растёт вместе с телом, а голова медленнее: у высоких она и на вид чуть длиннее.
            for s in Slider::ALL.into_iter().filter(|s| matches!(s.info().group, Group::Body | Group::Muscles) && !matches!(s, Slider::NeckLength | Slider::Height)) {
                for v in [0.0, 100.0] {
                    let mut p = person(30.0);
                    p.set(s, v);
                    let share = whole(sides(&model, &p));
                    assert!((0.94..1.06).contains(&share), "{sex:?}: {} = {v} делает шею в {share:.2} раза длиннее", s.info().id);
                }
            }
            for age in [50.0, 65.0, 80.0, 90.0] {
                let mut p = person(age);
                p.set(Slider::Stoop, 0.0);
                let share = whole(sides(&model, &p));
                // Рост к старости убывает, а шея нет, поэтому её доля в росте чуть больше.
                assert!((0.92..1.09).contains(&share), "{sex:?} {age} лет, прямой: шея в {share:.2} раза длиннее");
                // На вытянутой шее горбатому голову не удержать: шея у него короче, чем была. Спереди она чуть тянется, потому что голова
                // приподнята, а сбоку и сзади втянута в плечи.
                for stoop in [50.0, 100.0] {
                    p.set(Slider::Stoop, stoop);
                    let now = sides(&model, &p);
                    let share = whole(now);
                    assert!((0.45..if stoop > 50.0 { 1.02 } else { 1.09 }).contains(&share), "{sex:?} {age} лет, сутулость {stoop}: шея в {share:.2} раза длиннее");
                    assert!(now[0] / usual[0] < 1.45, "{sex:?} {age} лет, сутулость {stoop}: шея спереди вытянута в {:.2} раза", now[0] / usual[0]);
                }
            }
        }
    }

    /// Слова владельца, 29.12: «хочу, чтоб максимально наклонённые вниз плечи выглядели не ниже, чем на приложенном фото». На фото 36 градусов.
    #[test]
    fn shoulders_never_slope_more_than_in_the_photo() {
        use Slider::*;
        let model = model();
        let range = model.part("skin");
        let faces: Vec<[usize; 3]> = model.triangles[range.start as usize..range.end as usize].chunks_exact(3).map(|t| [0, 1, 2].map(|k| t[k] as usize))
            .filter(|t| t.iter().all(|&i| model.rest[i].x > 0.2 && (4.5..6.5).contains(&model.rest[i].y))).collect();
        let sets: [(&[(Slider, f32)], f32); 5] = [
            (&[], 33.0),
            (&[(ShoulderSlope, 100.0)], 36.0),
            (&[(ShoulderSlope, 100.0), (NeckLength, 100.0), (Shoulders, 0.0)], 36.0),
            (&[(ShoulderSlope, 100.0), (LegLength, 0.0), (SexLook, 0.0), (TrainShoulders, 0.0)], 36.0),
            // Бычья шея поднимает трапеции, и линия от этого круче, но плечи не ниже.
            (&[(ShoulderSlope, 100.0), (NeckLength, 100.0), (Shoulders, 0.0), (NeckWidth, 100.0), (TrainNeck, 100.0), (TrainBack, 100.0)], 38.5),
        ];
        for (sex, age) in [(Sex::Male, 28.0), (Sex::Female, 28.0), (Sex::Male, 70.0), (Sex::Female, 70.0)] {
            for (set, most) in &sets {
                let mut p = Person { sex, age, weight: 42.0, ..Default::default() };
                p.set(Slider::Stoop, 0.0);
                set.iter().for_each(|(s, v)| p.set(*s, *v));
                let shape = Shape::new(&model, &p);
                let bones = pose::bones(&model, &shape, Motion { stoop: pose::stoop(&p), ..Default::default() });
                let skin: Vec<[glam::Vec3; 3]> = faces.iter().map(|t| t.map(|i| shape.stand(&model, &bones, i))).collect();
                let half = skin.iter().flatten().map(|q| q.x).fold(0.0, f32::max);
                // Самая высокая точка кожи на этом удалении от середины, и прямая через них от корня шеи до сустава.
                let top = |x: f32| skin.iter().flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])]).filter(|(a, b)| (a.x > x) != (b.x > x))
                    .map(|(a, b)| a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x)).fold(f32::MIN, f32::max);
                let line: Vec<(f32, f32)> = (0..12).map(|k| (0.36 + 0.04 * k as f32) * half).map(|x| (x, top(x))).collect();
                let middle = line.iter().fold((0.0, 0.0), |m, q| (m.0 + q.0 / 12.0, m.1 + q.1 / 12.0));
                let (cross, wide) = line.iter().fold((0.0, 0.0), |m, q| (m.0 + (q.0 - middle.0) * (q.1 - middle.1), m.1 + (q.0 - middle.0).powi(2)));
                let slope = (-cross / wide).atan().to_degrees();
                assert!((15.0..*most).contains(&slope), "{sex:?} {age} лет, {:?}: скат {slope:.1}°", set.iter().map(|(s, v)| (s.info().id, *v)).collect::<Vec<_>>());
            }
        }
    }

    /// Слова владельца, 30.12: «взгляд был всё ещё направлен прямо… голова приподнята», «шея идеально прямо сгорблена», «есть статные старики».
    /// Голова горбатого смотрит вперёд, а шея идёт дугой: низ её наклонён сильнее, чем верх. У статного она почти как у молодого.
    #[test]
    fn a_hunched_neck_is_an_arc_and_the_gaze_is_level() {
        let model = model();
        for sex in [Sex::Male, Sex::Female] {
            let lean = |age: f32, stoop: f32| {
                let mut p = Person { sex, age, weight: 42.0, ..Default::default() };
                p.set(Slider::Stoop, stoop);
                let shape = Shape::new(&model, &p);
                let (turn, _) = pose::turns(&model, &shape, Motion { stoop: pose::stoop(&p), ..Default::default() });
                ["neck_01", "neck_02", "head"].map(|b| { let v = turn[model.bone_index(b)] * glam::Vec3::Y; v.z.atan2(v.y).to_degrees() })
            };
            let [low, high, head] = lean(88.0, 100.0);
            assert!(low > 1.8 * high && high > 6.0, "{sex:?}: шея прямая палка: низ {low:.0}°, верх {high:.0}°");
            assert!(head.abs() < 4.0, "{sex:?}: взгляд опущен на {head:.0}°");
            let [low, ..] = lean(88.0, 0.0);
            assert!(low < 12.0, "{sex:?}: статный старик ссутулился, шея наклонена на {low:.0}°");
        }
    }
}
