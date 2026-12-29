//! Движок «Генофонда»: из описания персонажа делает трёхмерного человека и рисует его.

pub mod anatomy;
mod blend;
pub mod camera;
mod contour;
mod crease;
mod drape;
mod joint_skin;
pub mod flesh;
pub mod hair;
pub mod joints;
mod legs;
pub mod lips;
pub mod look;
mod marks;
pub mod model;
mod nearest;
mod outline;
pub mod pose;
mod relief;
pub mod render;
pub mod roots;
mod ruler;
mod sack;
mod seam;
pub mod shape;
pub mod tape;
pub mod tissue;
pub mod touch;
mod waist;

pub use camera::{Camera, Framing};
pub use look::{Backdrop, Eyes, Outfit};
pub use model::Model;
pub use pose::{Activity, Motion};
pub use render::{Frame, Renderer};
pub use shape::Shape;
pub use waist::LONGEST as LONGEST_BELT;
