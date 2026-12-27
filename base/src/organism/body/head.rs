use super::{EyePoses, HeadPose};
use crate::organism::units::*;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, Reflect)]
pub enum Expression {
    #[default]
    Neutral,
    Happy,
    Sad,
    Angry,
    Surprised,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, Reflect)]
pub enum HairColor {
    #[default]
    Black,
    Brown,
    Blonde,
    Red,
    Gray,
}

#[derive(Component, Debug, Clone, Default, PartialEq, Serialize, Deserialize, Reflect)]
#[reflect(Component)]
pub struct Face {
    pub condition: Percent,
    pub expression: Expression,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Reflect)]
pub struct Eye {
    pub condition: Percent,
    pub acuity: Percent,
    /// 单眼水平视野。
    pub field_of_view: Degrees,
}

impl Default for Eye {
    fn default() -> Self {
        Self {
            condition: Percent::default(),
            acuity: Percent::default(),
            field_of_view: Degrees::new(160.0),
        }
    }
}

paired_organs!(Eyes, LeftEye, RightEye, Eye);

/// 单耳的物理能力。听到的声音由感知脑的 Hearing 保存。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Reflect)]
pub struct Ear {
    pub condition: Percent,
    pub sensitivity: Percent,
    pub minimum_frequency: Hertz,
    pub maximum_frequency: Hertz,
}

impl Default for Ear {
    fn default() -> Self {
        Self {
            condition: Percent::default(),
            sensitivity: Percent::default(),
            minimum_frequency: Hertz::new(20.0),
            maximum_frequency: Hertz::new(20_000.0),
        }
    }
}

paired_organs!(Ears, LeftEar, RightEar, Ear);

#[derive(Component, Debug, Clone, Default, PartialEq, Serialize, Deserialize, Reflect)]
#[reflect(Component)]
pub struct Nose {
    pub condition: Percent,
    pub sensitivity: Percent,
}

#[derive(Component, Debug, Clone, PartialEq, Serialize, Deserialize, Reflect)]
#[reflect(Component)]
pub struct Mouth {
    pub condition: Percent,
    pub jaw_force: Newtons,
}

impl Default for Mouth {
    fn default() -> Self {
        Self {
            condition: Percent::default(),
            jaw_force: Newtons::new(400.0),
        }
    }
}

#[derive(Component, Debug, Clone, PartialEq, Serialize, Deserialize, Reflect)]
#[reflect(Component)]
pub struct Hair {
    pub condition: Percent,
    pub length: Millimeters,
    pub color: HairColor,
}

impl Default for Hair {
    fn default() -> Self {
        Self {
            condition: Percent::default(),
            length: Millimeters::new(50.0),
            color: HairColor::default(),
        }
    }
}

#[derive(Bundle, Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Head {
    #[serde(default)]
    pub pose: HeadPose,
    #[serde(default)]
    pub eye_poses: EyePoses,
    pub face: Face,
    pub eyes: Eyes,
    pub ears: Ears,
    pub nose: Nose,
    pub mouth: Mouth,
    pub hair: Hair,
}
