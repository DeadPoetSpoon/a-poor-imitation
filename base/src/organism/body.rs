//! 器官的结构、局部状态与实际功能。
pub mod feet;
pub mod hands;
pub mod head;
pub mod torso;

use bevy::prelude::*;
pub use feet::*;
pub use hands::*;
pub use head::*;
pub use torso::*;

#[derive(Bundle, Default)]
pub struct Body {
    pub head: Head,
    pub torso: Torso,
    pub hands: Hands,
    pub feet: Feet,
}
