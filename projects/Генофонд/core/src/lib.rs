//! Ядро «Генофонда»: что такое человек и по каким правилам он устроен.
//! Здесь нет графики и окон, поэтому ядро можно подключить к любой игре.

pub mod aging;
pub mod albinism;
pub mod balding;
pub mod barber;
pub mod code;
pub mod family;
pub mod fat;
pub mod genes;
pub mod genome;
pub mod growth;
pub mod history;
pub mod lashes;
pub mod lineage;
pub mod luck;
pub mod marks;
pub mod metabolism;
pub mod names;
pub mod parts;
pub mod peoples;
pub mod pelt;
pub mod person;
pub mod pigment;
pub mod place;
pub mod posture;
pub mod race;
pub mod random;
pub mod sliders;
pub mod squint;
pub mod stats;
pub mod training;
pub mod units;
pub mod village;

pub use aging::Aging;
pub use balding::Balding;
pub use family::{Family, Likeness, Refusal, Relative};
pub use genes::{Gene, Library};
pub use genome::Genome;
pub use history::History;
pub use parts::Part;
pub use pelt::Pelt;
pub use person::{Mole, Person, Sex};
pub use pigment::Pigment;
pub use race::{Race, Size};
pub use sliders::{COUNT, Group, Info, Role, Slider};
pub use village::Village;
