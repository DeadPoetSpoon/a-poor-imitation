use crate::organism::units::*;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Reflect)]
pub struct Foot {
    pub condition: Percent,
    pub length: Meters,
    pub balance: Percent,
}

impl Default for Foot {
    fn default() -> Self {
        Self {
            condition: Percent::default(),
            length: Meters::new(0.26),
            balance: Percent::default(),
        }
    }
}

paired_organs!(Feet, LeftFoot, RightFoot, Foot);
