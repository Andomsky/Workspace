//! Карта корней: где на голове и лице растут волосы и что из них выпало с возрастом.
//! На голову смотрим из её середины, поэтому место на карте это просто направление. По карте шейдер
//! красит кожу между прядями, а `Baldness` решает, каких прядей уже нет.

use genofond_core::Balding;
use glam::Vec3;

/// Столбцы идут вокруг головы, строки от макушки вниз. Те же числа в инструменты/модель/hair.py и в шейдере.
pub const WIDE: usize = 128;
pub const TALL: usize = 64;
const MIDDLE: Vec3 = Vec3::new(0.0, 7.45, 0.35);
/// До какого расстояния от края зоны различает карта, в десятках сантиметров.
const REACH: f32 = 0.12;

/// Направление на точку из середины головы.
pub fn way(p: Vec3) -> Vec3 {
    (p - MIDDLE).normalize_or(Vec3::Y)
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Как лысеет этот человек. У мужчин линия лба отступает, сначала у висков, на макушке появляется
/// пятно, потом они сходятся, и остаётся венчик. У женщин волосы только редеют на темени.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Baldness(pub Balding);

impl Baldness {
    pub fn any(&self) -> bool {
        self.0 != Balding::default()
    }

    /// Насколько место внутри оставшихся волос: больше 0 внутри. Меряется как `REACH`.
    fn inside(&self, w: Vec3) -> f32 {
        let Balding { front, crown, thin } = self.0;
        // Угол от макушки вперёд: линия лба у взрослого около 56 градусов.
        let pitch = w.z.atan2(w.y.max(1e-3));
        let x = w.x.abs();
        let temple = smooth(0.16, 0.44, x) * (1.0 - smooth(0.66, 0.86, x));
        let line = 1.12 - 0.62 * smooth(0.0, 0.55, front) * temple - 1.35 * smooth(0.30, 1.0, front) * (1.0 - smooth(0.62, 0.92, x));
        let ahead = if w.y > 0.05 { (line - pitch) * 0.9 } else { 1.0 };
        // Пятно на макушке растёт от монеты до всего темени.
        let spot = w.dot(Vec3::new(0.0, 0.862, -0.507).normalize()).clamp(-1.0, 1.0).acos();
        let around = if crown > 0.02 { (spot - 0.78 * smooth(0.0, 1.0, crown)) * 0.9 } else { 1.0 };
        // Венчик над ушами и на затылке остаётся всегда.
        let rim = (0.40 - 0.10 * smooth(0.6, 1.0, front.max(crown)) - w.y) * 0.9;
        let top = smooth(0.35, 0.75, w.y);
        rim.max(ahead.min(around)).min(REACH) - thin * top * 0.13
    }

    /// Какая доля волос здесь осталась. Край неровный: волосы у него редеют, а не обрываются.
    pub fn kept(&self, root: Vec3) -> f32 {
        if self.any() { smooth(-0.07, 0.10, self.inside(way(root))) } else { 1.0 }
    }
}

/// Карты зон из данных модели: насколько клетка внутри зоны роста, 128 это край.
pub struct Roots {
    maps: Vec<Vec<u8>>,
    ways: Vec<Vec3>,
}

/// Что из растительности сейчас на человеке: номера карт. Борода и усы могут быть сбриты.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Zones {
    /// Где растут сами волосы и где вообще растут волосы на голове: там щетина или пушок.
    pub hair: Option<usize>,
    pub scalp: usize,
    /// Где у мужчин вообще растёт борода: там же проступает щетина.
    pub face: usize,
    pub beard: Option<usize>,
    pub moustache: Option<usize>,
}

impl Roots {
    pub fn new(maps: &[u8]) -> Roots {
        let ways = (0..TALL * WIDE).map(|i| {
            let (down, round) = (((i / WIDE) as f32 + 0.5) / TALL as f32 * std::f32::consts::PI, ((i % WIDE) as f32 + 0.5) / WIDE as f32 * std::f32::consts::TAU - std::f32::consts::PI);
            Vec3::new(down.sin() * round.sin(), down.cos(), down.sin() * round.cos())
        }).collect();
        Roots { maps: maps.chunks_exact(TALL * WIDE).map(|m| m.to_vec()).collect(), ways }
    }

    /// Картинка для видеокарты: волосы, щетина на голове и на лице, борода, усы.
    pub fn paint(&self, zones: Zones, bald: Baldness) -> Vec<[u8; 4]> {
        let cell = |map: Option<usize>, i: usize| map.map_or(0, |m| self.maps[m][i]);
        (0..TALL * WIDE).map(|i| {
            let left = if bald.any() { ((bald.inside(self.ways[i]) / REACH).clamp(-1.0, 1.0) * 127.0 + 128.0) as u8 } else { 255 };
            [cell(zones.hair, i).min(left), self.maps[zones.scalp][i].min(left).max(self.maps[zones.face][i]), cell(zones.beard, i), cell(zones.moustache, i)]
        }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Лоб, виски, темя, макушка, затылок, место над ухом: что остаётся на каждой ступени.
    #[test]
    fn men_go_bald_from_the_temples_and_keep_the_rim() {
        let at = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
        let (brow, temple, top, crown, nape, over_ear) = (at(0.0, 8.10, 1.10), at(0.42, 8.02, 0.92), at(0.0, 8.44, 0.30), at(0.0, 8.28, -0.20), at(0.0, 7.30, -0.45), at(0.74, 7.55, 0.20));
        let kept = |front: f32, crown_: f32, p: Vec3| Baldness(Balding { front, crown: crown_, thin: 0.0 }).kept(p);
        for p in [brow, temple, top, crown, nape, over_ear] {
            assert_eq!(kept(0.0, 0.0, p), 1.0);
        }
        assert!(kept(0.35, 0.0, temple) < 0.4 && kept(0.35, 0.0, brow) > 0.6 && kept(0.35, 0.0, crown) > 0.95, "сначала виски");
        assert!(kept(0.0, 0.5, crown) < 0.1 && kept(0.0, 0.5, brow) > 0.95, "или сначала макушка");
        for p in [brow, temple, top, crown] {
            assert!(kept(1.0, 1.0, p) < 0.05, "{p}: {}", kept(1.0, 1.0, p));
        }
        for p in [nape, over_ear] {
            assert!(kept(1.0, 1.0, p) > 0.8, "венчик остаётся: {p} {}", kept(1.0, 1.0, p));
        }
    }

    #[test]
    fn women_only_thin_on_the_top() {
        let bald = Baldness(Balding { front: 0.0, crown: 0.0, thin: 0.8 });
        let (top, nape) = (bald.kept(Vec3::new(0.0, 8.44, 0.30)), bald.kept(Vec3::new(0.0, 7.30, -0.45)));
        assert!(top > 0.2 && top < 0.8 && nape > 0.95, "темя {top}, затылок {nape}");
    }
}
