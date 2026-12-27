use crate::organism::units::*;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Reflect)]
pub struct Hand {
    pub condition: Percent,
    pub grip_strength: Newtons,
    pub dexterity: Percent,
}

impl Default for Hand {
    fn default() -> Self {
        Self {
            condition: Percent::default(),
            grip_strength: Newtons::new(400.0),
            dexterity: Percent::default(),
        }
    }
}

#[derive(Component, Debug, Clone, Default, PartialEq, Serialize, Deserialize, Reflect)]
#[reflect(Component)]
pub struct Hands {
    pub left: Hand,
    pub right: Hand,
}
