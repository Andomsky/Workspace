//! Губы. Регулировки, которые складываются одна с другой, быстро портят такую тонкую форму: губа
//! выворачивается, исчезает или растягивается в «улыбку». Поэтому форму считаем заново для каждого
//! человека: линия рта, верхний и нижний край красной каймы, лук Купидона, сужение к уголкам, выступ.
//! Ползунки меняют эти размеры, и что бы ни выбрали, получаются губы.
//!
//! Вокруг рта у модели лежат ровные кольца по 38 точек: кольцо 1 это линия, где губы сходятся,
//! кольцо 7 край каймы, кольца 8-10 кожа рядом, она плавно идёт за губами.

use genofond_core::{Aging, COUNT, Part, Person, Sex, Slider};
use glam::Vec3;

const RINGS: usize = 11;
const LINE: usize = 1;
const EDGE: usize = 7;
/// Какую долю расстояния от линии рта до носа и до складки над подбородком может занять губа: полоска кожи остаётся всегда.
const ROOM: [f32; 2] = [0.70, 0.80];
/// Во сколько раз губа может быть выше, чем обычно у этого народа, сколько бы ползунков ни сложилось: верхняя и нижняя.
const TALLER: [f32; 2] = [1.75, 1.65];
/// Кожа у уголков рта разглажена полностью до первого расстояния от уголка и совсем не тронута после второго.
const SMOOTH: [f32; 2] = [0.06, 0.20];
/// Рот не шире этой доли лица на своей высоте. У обычных жителей 0,41–0,53, у самых широкоротых 0,58. Иначе на узком низу лица
/// уголки рта заходили за щёку, и кожа там ломалась.
const WIDEST: f32 = 0.58;
/// Сколько рядов кожи за кольцами едут вслед за губами, всё слабее.
const AROUND: usize = 5;
/// Какая доля сдвига нижней челюсти достаётся нижней губе по кольцам от линии рта до края.
const JAW: [f32; EDGE] = [0.0, 0.20, 0.45, 0.65, 0.80, 0.90, 0.95];
/// Насколько кожа вокруг губ идёт за их краем, по кольцам 8, 9 и 10.
const SKIN: [f32; 3] = [0.62, 0.30, 0.10];

/// Высота красной каймы посередине рта, сверху и снизу, в мм при ширине рта 48 мм: женщины, мужчины.
/// Источники в KNOWLEDGE.md, «Губы». Порядок народов как в `Person::ancestry`.
/// Пропорции сверены со снимками CK3 (владелец, 29.12): верхняя губа 0,16–0,19 ширины рта, нижняя 0,19–0,21. Прежняя верхняя губа
/// европеоидов в 6–7 мм выглядела ниткой над тяжёлой нижней.
const RED: [[(f32, f32); 2]; 3] = [[(11.6, 12.0), (11.2, 12.0)], [(9.2, 9.6), (8.2, 9.2)], [(8.3, 10.0), (7.3, 9.2)]];
/// Насколько губы выступают у каждого народа.
const FORWARD: [f32; 3] = [1.18, 1.0, 0.94];

/// Доля высоты каймы и доля выступа по кольцам от линии рта до края.
const UPPER: ([f32; EDGE], [f32; EDGE]) = ([0.0, 0.08, 0.22, 0.40, 0.59, 0.80, 1.0], [0.0, 0.17, 0.46, 0.72, 0.88, 0.98, 1.0]);
const LOWER: ([f32; EDGE], [f32; EDGE]) = ([0.0, 0.05, 0.14, 0.28, 0.48, 0.74, 1.0], [0.0, 0.24, 0.56, 0.86, 1.0, 0.92, 0.56]);

struct Column {
    points: [usize; RINGS],
    /// Место вдоль рта: 1 левый угол, 0 середина, -1 правый угол.
    s: f32,
    /// 1 у верхней губы, -1 у нижней, 0 в углах.
    side: f32,
    /// Кожа между краем губы и последним кольцом у нейтрального лица: какой она ширины и на каких её долях лежат кольца 8 и 9.
    skin: f32,
    parts: [f32; 2],
}

pub struct Lips {
    columns: Vec<Column>,
    /// Как из точек линии рта получить её середину, наклон и изгиб вглубь: веса каждой точки.
    level: Vec<Vec<f32>>,
    arch: Vec<Vec<f32>>,
    /// Кожа за последним кольцом, ряд за рядом: точка и её соседи. Номера соседей: сначала столбцы, потом сами эти точки. Остальные
    /// соседи стоят на месте, их только считаем.
    around: Vec<(usize, Vec<usize>, f32)>,
    /// Кожа у уголков рта: точка, её соседи и насколько её разглаживать.
    smooth: Vec<(usize, Vec<usize>, f32)>,
}

/// Размеры губ одного человека, в долях полуширины рта.
#[derive(Clone, Copy, Debug)]
pub struct Form {
    pub upper: f32,
    pub lower: f32,
    /// Насколько вершины лука выше ложбинки между ними и как далеко они от середины.
    bow: f32,
    bow_at: f32,
    /// Как губы сужаются к уголкам: чем больше, тем дольше остаются полными.
    ends: [f32; 2],
    /// Бугорок посередине верхней губы и волна линии рта.
    bead: f32,
    wave: f32,
    /// Уголки левый и правый: выше нуля приподняты.
    pub corners: [f32; 2],
    out: [f32; 2],
    /// Ложбинка посередине нижней губы, меньше нуля выпуклость.
    split: f32,
}

fn bell(x: f32) -> f32 {
    (-x * x).exp()
}

impl Form {
    /// `effect`: насколько действует каждый ползунок, от −1 до 1. Губы слушают общий предел крайностей, как и всё лицо.
    pub fn of(p: &Person, effect: &[f32; COUNT]) -> Form {
        use Slider::*;
        let v = |s: Slider| effect[s as usize];
        let base = p.base(Part::Mouth);
        let sex = (p.sex == Sex::Male) as usize;
        let sum = |f: &dyn Fn(usize) -> f32| (0..3).map(|k| base[k] * f(k)).sum::<f32>();
        let aging = Aging::of(p);
        // У маленьких губы мягкие и «домиком», у старых тонкие: зубов меньше, ткани усохли.
        let child = (1.0 - p.age / 14.0).clamp(0.0, 1.0);
        let old = ((p.age - 45.0) / 45.0).clamp(0.0, 1.0);
        let thin = [1.0 - 0.18 * old - 0.36 * aging.bone, 1.0 - 0.12 * old - 0.30 * aging.bone];
        // Ход в обе стороны неодинаков: тонкие губы ещё губы, а полные не превращаются в шар.
        let times = |x: f32, less: f32, more: f32| (x * if x < 0.0 { less } else { more }).exp();
        let full = times(v(LipFullness), 0.80, 0.50) * times(v(MouthTall), 0.25, 0.22);
        let mm = 1.0 / 24.0;
        let within = |x: f32, low: f32, high: f32| {
            let t = ((x - low) / (high - low)).max(0.0);
            low + (high - low) * t / (1.0 + t.powi(4)).powf(0.25)
        };
        let usual = [sum(&|k| RED[k][sex].0), sum(&|k| RED[k][sex].1)];
        let upper = within(usual[0] * full * times(v(UpperLip), 0.50, 0.40) * thin[0], 1.4, usual[0] * TALLER[0]);
        let lower = within(usual[1] * full * times(v(LowerLip), 0.45, 0.34) * thin[1], 3.0, usual[1] * TALLER[1]);
        let shape = v(LipShape);
        let bow = (1.7 + if shape < 0.0 { 1.7 } else { 2.7 } * shape + 0.7 * child).clamp(0.0, 0.5 * upper + 0.3) * (1.0 - 0.4 * old);
        let out = sum(&|k| FORWARD[k]) * (1.0 + 0.34 * v(LipsOut)) * (1.0 - 0.38 * aging.bone);
        let plump = |height: f32, usual: f32| (height / usual).powf(0.45);
        let lean = p.signed(AsymSag) * 0.5;
        let corner = -0.10 + if v(MouthCorners) < 0.0 { 4.0 } else { 3.2 } * v(MouthCorners);
        let droop = 2.4 * aging.droop;
        let bead = 0.62 - if v(UpperLipMiddle) < 0.0 { 1.9 } else { 1.5 } * v(UpperLipMiddle) + 0.5 * child;
        let wave = 0.55 + if v(LipLine) < 0.0 { 0.50 } else { 1.5 } * v(LipLine);
        // Бугорок и волна вместе не делают из линии рта клюв: опускаются они не глубже 2,4 мм.
        let calm = (2.4 / (bead.max(0.0) + 0.6 * wave.max(0.0)).max(0.1)).min(1.0);
        // К уголкам губы сужаются дугой. Быстрее нельзя: нижняя губа сошлась бы клином, а верхняя торчала бы зубцом посередине.
        let ends = |usual: f32, less: f32, more: f32| usual * (if v(LipEnds) < 0.0 { less } else { more } * v(LipEnds)).exp();
        Form {
            upper: upper * mm,
            lower: lower * mm,
            bow: bow * mm,
            // Между вершинами лука у людей 0,15–0,32 ширины рта: ближе они сливаются в один острый зубец.
            bow_at: 0.24 * (1.0 + 0.34 * v(BowWidth)) * (1.0 - 0.04 * shape.max(0.0)),
            ends: [(ends(1.75, 0.42, 0.75) * (-0.18 * shape.max(0.0)).exp()).max(1.1), ends(3.3, 0.36, 0.60)],
            bead: bead * calm * mm,
            wave: wave * calm * mm,
            corners: [corner - droop * (1.0 + lean), corner - droop * (1.0 - lean)].map(|c| c * mm),
            out: [0.33 * out * plump(upper, 8.0), 0.275 * out * plump(lower, 11.0)],
            split: 0.25 + 1.3 * v(LipSplit),
        }
    }

    /// Насколько линия рта в этом месте выше или ниже прямой между его краями.
    fn line(&self, s: f32) -> f32 {
        let corner = self.corners[(s < 0.0) as usize];
        // Мягкая волна: под бугорком линия ниже, к краям чуть поднимается и у самого угла снова опускается в ямочку.
        -self.bead * bell(s / (0.19 + 0.06 * (self.bead * 24.0 - 0.7).clamp(0.0, 1.0))) + self.wave * bell((s.abs() - 0.50) / 0.27) + corner * s.abs().powi(3)
    }

    /// Высота каймы: верхней (`side` 1) или нижней.
    fn height(&self, side: f32, s: f32) -> f32 {
        // Нижняя губа кончается раньше верхней: у самых углов рта её красной каймы нет.
        let taper = |power: f32| (1.0 - (s.abs() / if side > 0.0 { 1.0 } else { 0.92 }).powf(power)).max(0.0);
        if side > 0.0 {
            self.upper * taper(self.ends[0]) + self.bow * bell((s.abs() - self.bow_at) / (0.6 * self.bow_at)) * taper(4.0)
        } else {
            // Ложбинка узкая, а выпуклость широкая: узкая вышла бы остриём.
            let middle = if self.split > 0.0 { -self.split * (0.09 * bell(s / 0.16) - 0.05 * bell((s.abs() - 0.38) / 0.20)) } else { -0.06 * self.split * bell(s / 0.42) };
            self.lower * taper(self.ends[1]) * (1.0 + middle)
        }
    }

    /// Выступ каймы вперёд в её самом полном месте.
    fn swell(&self, side: f32, s: f32) -> f32 {
        // К самому углу губы плоские и ложатся вровень с щекой: иначе щель между ними продолжалась бы тёмным крючком.
        let along = (1.0 - s.abs().powf(3.2)).max(0.0) * (0.45 + 0.55 * (1.0 - s.abs().powf(2.2)).max(0.0));
        if side > 0.0 {
            self.out[0] * along
        } else {
            self.out[1] * along * (1.0 + self.split * (0.15 * bell((s.abs() - 0.38) / 0.20) - 0.26 * bell(s / 0.17)))
        }
    }
}

impl Lips {
    pub fn new(rest: &[Vec3], columns: &[[usize; RINGS]], skin: &[u16]) -> Lips {
        let mut web: std::collections::BTreeMap<usize, std::collections::BTreeSet<usize>> = Default::default();
        for t in skin.chunks_exact(3) {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])].map(|(a, b)| (a as usize, b as usize)) {
                web.entry(a).or_default().insert(b);
                web.entry(b).or_default().insert(a);
            }
        }
        let mut taken: std::collections::BTreeSet<usize> = columns.iter().flatten().copied().collect();
        let (mut row, mut around): (Vec<usize>, _) = (columns.iter().map(|c| c[RINGS - 1]).collect(), vec![]);
        for _ in 0..AROUND {
            let next: std::collections::BTreeSet<usize> = row.iter().flat_map(|i| web[i].iter().copied()).filter(|i| !taken.contains(i)).collect();
            taken.extend(&next);
            around.extend(next.iter().copied());
            row = next.into_iter().collect();
        }
        let place: std::collections::HashMap<usize, usize> = columns.iter().map(|c| c[RINGS - 1]).chain(around.iter().copied()).enumerate().map(|(k, i)| (i, k)).collect();
        // У уголков рта кожа в сетке сложена гармошкой: там её разглаживаем, к щеке и к середине рта всё слабее.
        let corners = [1.0f32, -1.0].map(|side| rest[columns.iter().map(|c| c[EDGE]).max_by(|a, b| (rest[*a].x * side).total_cmp(&(rest[*b].x * side))).expect("столбцы есть")]);
        let smooth = columns.iter().flat_map(|c| c[EDGE + 1..].iter().copied()).chain(around.iter().copied()).filter_map(|i| {
            let far = corners.iter().map(|c| c.distance(rest[i])).fold(f32::MAX, f32::min);
            let share = 1.0 - ((far - SMOOTH[0]) / (SMOOTH[1] - SMOOTH[0])).clamp(0.0, 1.0);
            (share > 0.0).then(|| (i, web[&i].iter().copied().collect(), share * share * (3.0 - 2.0 * share)))
        }).collect();
        let around = around.into_iter().map(|i| (i, web[&i].iter().filter_map(|n| place.get(n).copied()).collect(), 1.0 / web[&i].len() as f32)).collect();
        let wide = columns.iter().map(|c| rest[c[LINE]].x).fold(0.0, f32::max);
        let corner = (0..columns.len()).min_by(|a, b| rest[columns[*a][LINE]].x.total_cmp(&rest[columns[*b][LINE]].x)).expect("столбцы есть");
        let columns: Vec<Column> = columns.iter().enumerate().map(|(k, c)| Column {
            points: *c,
            s: (rest[c[LINE]].x / wide).clamp(-1.0, 1.0),
            side: if k == 0 || k == corner { 0.0 } else if k < corner { 1.0 } else { -1.0 },
            skin: rest[c[EDGE]].distance(rest[c[RINGS - 1]]),
            parts: [EDGE + 1, EDGE + 2].map(|ring| rest[c[EDGE]].distance(rest[c[ring]]) / rest[c[EDGE]].distance(rest[c[RINGS - 1]]).max(1e-4)),
        }).collect();
        let s: Vec<f32> = columns.iter().map(|c| c.s).collect();
        Lips { level: fit(&s, &[0, 1]), arch: fit(&s, &[0, 1, 2, 4]), columns, around, smooth }
    }

    /// У самого угла все кольца губ сходятся в точку, нормали там стоят вкривь, и свет рисовал тёмный крючок. Берём их у щеки рядом.
    pub fn level_corners(&self, normals: &mut [Vec3]) {
        for side in [1.0f32, -1.0] {
            let cheek = self.columns.iter().filter(|c| c.s * side > 0.9).flat_map(|c| [EDGE + 2, EDGE + 3].map(|r| normals[c.points[r]])).sum::<Vec3>().normalize_or(Vec3::Z);
            for c in self.columns.iter().filter(|c| c.s * side > 0.70) {
                let t = ((c.s.abs() - 0.70) / 0.26).clamp(0.0, 1.0);
                for ring in 0..=EDGE + 1 {
                    let part = t * t * (3.0 - 2.0 * t) * if ring > EDGE { 0.7 } else { 1.0 };
                    normals[c.points[ring]] = normals[c.points[ring]].lerp(cheek, part).normalize_or(cheek);
                }
            }
        }
    }

    /// Точки самих губ: от нутра рта до края каймы.
    pub fn red(&self) -> impl Iterator<Item = usize> + '_ {
        self.columns.iter().flat_map(|c| c.points[..=EDGE].iter().copied())
    }

    /// Лепит губы этого человека на месте рта, который уже есть у лица: его ширина, высота и наклон остаются.
    /// `moved`: насколько ползунки лица сдвинули каждую точку. `room`: полуширина лица у рта, шире её доли `WIDEST` рту места нет.
    pub fn sculpt(&self, p: &Person, effect: &[f32; COUNT], moved: &[Vec3], room: f32, points: &mut [Vec3]) {
        let form = Form::of(p, effect);
        let sum = |weights: &[f32], axis: usize| self.columns.iter().zip(weights).map(|(c, w)| points[c.points[LINE]][axis] * w).sum::<f32>();
        let line = |rows: &[Vec<f32>], axis: usize| rows.iter().map(|w| sum(w, axis)).collect::<Vec<f32>>();
        let (x, y, z) = (line(&self.level, 0), line(&self.level, 1), line(&self.arch, 2));
        let x = [x[0], x[1] / (1.0 + (x[1] / (WIDEST * room)).powi(16)).powf(1.0 / 16.0)];
        let half = x[1];
        // Длинный нос, поднятый рот и полные губы вместе складывали кожу под носом, а низко стоящий рот над подбородком. Губа
        // отступает целиком, форма её не меняется.
        let short = [1.0, -1.0].map(|side| self.columns.iter().filter(|c| c.side == side && c.s.abs() < 0.6).map(|c| {
            let room = ROOM[(side < 0.0) as usize] * ((points[c.points[RINGS - 1]].y - points[c.points[LINE]].y) * side).max(0.2 * half);
            let t = half * form.height(side, c.s) / room;
            1.0 / (1.0 + t.powi(10)).powf(0.1)
        }).fold(1.0, f32::min));
        // Нижняя губа сидит на нижней челюсти и едет вперёд вместе с ней. Иначе выдвинутая челюсть оставляла рот в ямке.
        let below: Vec<f32> = self.columns.iter().filter(|c| c.side < 0.0 && c.s.abs() < 0.7).map(|c| moved[c.points[RINGS - 1]].z - moved[c.points[LINE]].z).collect();
        let jaw = below.iter().sum::<f32>() / below.len() as f32;
        let place = |c: &Column, ring: usize| {
            let s = c.s;
            let at = Vec3::new(x[0] + x[1] * s, y[0] + y[1] * s + half * form.line(s), z[0] + z[1] * s + z[2] * s * s + z[3] * s.powi(4));
            let k = ring - LINE;
            let (tall, out) = if c.side < 0.0 { LOWER } else { UPPER };
            // Углы рта: кольца расходятся в стороны, а не вверх и вниз.
            let aside = 0.05 * half * s.signum() * s.abs().powi(6) * k as f32 / (EDGE - LINE) as f32;
            // Желобок под носом продолжается ложбинкой на краю губы.
            let groove = if c.side > 0.0 { 0.022 * bell(s / 0.13) * out[k] } else { 0.0 };
            at + Vec3::new(aside, half * c.side * form.height(c.side, s) * tall[k] * short[(c.side < 0.0) as usize], half * (form.swell(c.side, s) * out[k] - groove) + if c.side < 0.0 { jaw * JAW[k] * (1.0 - s.abs().powi(4)) } else { 0.0 })
        };
        let mut new: Vec<[Vec3; RINGS]> = self.columns.iter().map(|c| std::array::from_fn(|ring| {
            let own = points[c.points[ring]];
            match ring {
                0 => own + place(c, LINE) - points[c.points[LINE]],
                LINE..=EDGE => place(c, ring),
                _ => own + (place(c, EDGE) - points[c.points[EDGE]]) * SKIN[ring - EDGE - 1],
            }
        })).collect();
        // Если между губой и носом или подбородком стало тесно, кожа там сжимается вся поровну, а не складывается у самого края.
        for (c, new) in self.columns.iter().zip(&mut new) {
            let (edge, far) = (new[EDGE], new[RINGS - 1]);
            let tight = ((0.92 - edge.distance(far) / c.skin.max(1e-4)) / 0.30).clamp(0.0, 1.0);
            for (k, part) in c.parts.into_iter().enumerate() {
                new[EDGE + 1 + k] = new[EDGE + 1 + k].lerp(edge.lerp(far, part), tight);
            }
        }
        // У углов рта кожа за краем губ в сетке сложена гармошкой, и рот продолжался бы тёмным крючком. Расправляем её: от угла
        // к щеке она идёт ровно.
        for (c, new) in self.columns.iter().zip(&mut new) {
            let part = ((c.s.abs() - 0.72) / 0.18).clamp(0.0, 1.0);
            if part > 0.0 {
                let (edge, away) = (new[EDGE], Vec3::new(c.s.signum(), 0.55 * c.side * (1.0 - c.s.abs()) / 0.28, -0.42).normalize());
                let short = 0.20 * half - (new[RINGS - 1] - edge).dot(away);
                let far = new[RINGS - 1] + away * short.max(0.0);
                for ring in EDGE + 1..RINGS {
                    let goal = edge.lerp(far, (ring - EDGE) as f32 / (RINGS - 1 - EDGE) as f32);
                    new[ring] = new[ring].lerp(goal, part);
                }
            }
        }
        // Кожа дальше от рта едет вслед за последним кольцом, всё слабее. Раньше она стояла на месте, и у широкого рта на ней был излом.
        let mut follow: Vec<Vec3> = self.columns.iter().zip(&new).map(|(c, new)| new[RINGS - 1] - points[c.points[RINGS - 1]]).collect();
        follow.resize(self.columns.len() + self.around.len(), Vec3::ZERO);
        for _ in 0..5 * AROUND {
            for (k, (_, near, share)) in self.around.iter().enumerate() {
                follow[self.columns.len() + k] = near.iter().map(|n| follow[*n]).sum::<Vec3>() * *share;
            }
        }
        self.around.iter().zip(&follow[self.columns.len()..]).for_each(|((i, ..), d)| points[*i] += *d);
        for (c, new) in self.columns.iter().zip(new) {
            c.points.iter().zip(new).for_each(|(i, q)| points[*i] = q);
        }
        // Гладкая кожа у уголков. Шаг вперёд и чуть меньший назад: складки уходят, а щека не проваливается.
        for step in 0..12 {
            let k = if step % 2 == 0 { 0.60 } else { -0.45 };
            let shift: Vec<Vec3> = self.smooth.iter().map(|(i, near, share)| (near.iter().map(|n| points[*n]).sum::<Vec3>() / near.len() as f32 - points[*i]) * *share * k).collect();
            self.smooth.iter().zip(shift).for_each(|((i, ..), d)| points[*i] += d);
        }
    }
}

/// Наименьшие квадраты: какие веса у точек дают коэффициенты при этих степенях `s`.
fn fit(s: &[f32], powers: &[i32]) -> Vec<Vec<f32>> {
    let n = powers.len();
    let value = |k: usize, s: f32| s.powi(powers[k]);
    let mut rows: Vec<Vec<f32>> = (0..n).map(|k| {
        let mut row: Vec<f32> = (0..n).map(|j| s.iter().map(|s| value(k, *s) * value(j, *s)).sum()).collect();
        row.extend(s.iter().map(|s| value(k, *s)));
        row
    }).collect();
    for k in 0..n {
        let lead = rows[k][k];
        rows[k].iter_mut().for_each(|v| *v /= lead);
        let row = rows[k].clone();
        for (j, other) in rows.iter_mut().enumerate().filter(|(j, _)| *j != k) {
            let part = other[k];
            debug_assert!(j < n);
            other.iter_mut().zip(&row).for_each(|(a, b)| *a -= part * b);
        }
    }
    rows.into_iter().map(|row| row[n..].to_vec()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Model;
    use crate::shape::Shape;
    use genofond_core::random::Random;

    /// Высоты каймы сверху и снизу посередине и подъём уголков над серединой линии рта, в миллиметрах.
    fn sizes(model: &Model, points: &[Vec3]) -> (f32, f32, f32) {
        let mid = |side: f32| model.lips.columns.iter().filter(|c| c.side == side).min_by(|a, b| a.s.abs().total_cmp(&b.s.abs())).unwrap();
        let tall = |c: &Column| (points[c.points[EDGE]].y - points[c.points[LINE]].y).abs() * 100.0;
        let corners = model.lips.columns.iter().filter(|c| c.side == 0.0).map(|c| points[c.points[LINE]].y).sum::<f32>() / 2.0;
        (tall(mid(1.0)), tall(mid(-1.0)), (corners - points[mid(-1.0).points[LINE]].y) * 100.0)
    }

    #[test]
    fn a_calm_face_does_not_smile() {
        let model = Model::load();
        for sex in [Sex::Female, Sex::Male] {
            for ancestry in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] {
                let shape = Shape::new(&model, &Person { sex, ancestry, age: 25.0, ..Default::default() });
                let (upper, lower, corners) = sizes(&model, &shape.points);
                assert!((-1.5..0.8).contains(&corners), "{sex:?} {ancestry:?}: уголки выше середины на {corners:.1} мм");
                assert!((4.5..15.0).contains(&upper) && (7.5..16.0).contains(&lower), "{sex:?} {ancestry:?}: губы {upper:.1} и {lower:.1} мм");
            }
        }
    }

    /// Владелец, 02.01.2027: «в редакторе почти всегда игра генерирует слишком маленький рот». Сначала основы, потом случайные люди: ширина от уголка до
    /// уголка как у живых (сводка обмеров в `face.FACES`), мм. Порядок народов как в `Person::ancestry`.
    #[test]
    fn mouths_are_as_wide_as_living_ones() {
        let model = Model::load();
        let living = [[52.9, 54.6], [46.9, 48.9], [48.6, 52.3]];
        let wide = |p: &Person| {
            let shape = Shape::new(&model, p);
            let corners: Vec<f32> = model.lips.columns.iter().filter(|c| c.side == 0.0).map(|c| shape.points[c.points[LINE]].x).collect();
            (corners[0] - corners[1]).abs() * 103.4 / shape.head_scale
        };
        let mut random = Random::new(8);
        for (people, sizes) in living.into_iter().enumerate() {
            let ancestry = std::array::from_fn(|k| (k == people) as u8 as f32);
            for (sex, size) in [Sex::Female, Sex::Male].into_iter().zip(sizes) {
                let base = wide(&Person { sex, ancestry, age: 25.0, ..Default::default() });
                assert!((-1.5..3.0).contains(&(base - size)), "{sex:?}, народ {people}: рот {base:.1} мм, у живых {size}");
                let all: Vec<f32> = std::iter::repeat_with(|| random.settler(ancestry)).filter(|p| p.sex == sex && p.age > 18.0).take(40).map(|p| wide(&p)).collect();
                let mean = all.iter().sum::<f32>() / all.len() as f32;
                assert!((mean - size).abs() < 3.0, "{sex:?}, народ {people}: у случайных людей рот {mean:.1} мм, у живых {size}");
            }
        }
    }

    #[test]
    fn any_sliders_give_real_lips() {
        let model = Model::load();
        let mut random = Random::new(3);
        for i in 0..200 {
            let mut p = random.person();
            p.age = 1.0 + (i * 7 % 99) as f32;
            // Половина людей: крайние положения всех ползунков рта.
            for s in Slider::ALL.into_iter().filter(|s| s.info().group == genofond_core::Group::Mouth) {
                p.set(s, if i % 2 == 0 { random.range(0.0, 100.0) } else if random.range(0.0, 1.0) < 0.5 { 0.0 } else { 100.0 });
            }
            let mut points = model.rest.clone();
            let effect = std::array::from_fn(|i| p.signed(Slider::ALL[i]));
            model.lips.sculpt(&p, &effect, &vec![Vec3::ZERO; points.len()], 0.5, &mut points);
            for c in model.lips.columns.iter().filter(|c| c.side != 0.0 && c.s.abs() < 0.85) {
                for r in LINE..EDGE {
                    let step = (points[c.points[r + 1]].y - points[c.points[r]].y) * c.side;
                    assert!(step > 0.0, "губа вывернулась: {p:?}");
                }
            }
            let (upper, lower, _) = sizes(&model, &points);
            assert!(upper > 0.8 && lower > 1.8 && upper < 22.0 && lower < 22.0, "губы {upper:.1} и {lower:.1} мм");
        }
    }
}
