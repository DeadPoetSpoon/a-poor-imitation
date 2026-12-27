//! 器官的结构、局部状态与实际功能。
// 同一实体不能挂两份同类型组件。每侧用独立的新类型，共享器官数据定义和默认值。
// Bundle 仅用于构造与整组插入/移除，运行时可单独查询、修改或移除任一侧。
macro_rules! paired_organs {
    (@side $side:ident, $part:ident) => {
        #[derive(Component, Deref, DerefMut, Debug, Clone, Default, PartialEq, Serialize, Deserialize, Reflect)]
        #[reflect(Component)]
        #[serde(transparent)]
        pub struct $side(pub $part);

        impl std::fmt::Display for $side {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                std::fmt::Display::fmt(&self.0, f)
            }
        }
    };
    ($pair:ident, $left:ident, $right:ident, $part:ident) => {
        paired_organs!(@side $left, $part);
        paired_organs!(@side $right, $part);

        #[derive(Bundle, Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
        pub struct $pair {
            pub left: $left,
            pub right: $right,
        }

        impl $pair {
            /// 生成器依赖固定的左、右采样顺序。
            pub fn parts_mut(&mut self) -> [&mut $part; 2] {
                [&mut self.left.0, &mut self.right.0]
            }
        }
    };
}

pub mod feet;
pub mod hands;
pub mod head;
pub mod pose;
pub mod torso;

use bevy::prelude::*;
pub use feet::*;
pub use hands::*;
pub use head::*;
pub use pose::*;
pub use torso::*;

#[derive(Bundle, Default)]
pub struct Body {
    pub pose: BodyPose,
    pub head: Head,
    pub torso: Torso,
    pub hands: Hands,
    pub feet: Feet,
}
