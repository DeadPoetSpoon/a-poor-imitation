use crate::organism::units::*;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Reflect)]
pub struct Heart {
    pub condition: Percent,
    pub rate: BeatsPerMinute,
    pub stroke_volume: Milliliters,
}

impl Default for Heart {
    fn default() -> Self {
        Self {
            condition: Percent::default(),
            rate: BeatsPerMinute::new(72.0),
            stroke_volume: Milliliters::new(70.0),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Reflect)]
pub struct Lung {
    pub condition: Percent,
    pub capacity: Milliliters,
    pub gas_exchange_efficiency: Percent,
}

impl Default for Lung {
    fn default() -> Self {
        Self {
            condition: Percent::default(),
            capacity: Milliliters::new(3_000.0),
            gas_exchange_efficiency: Percent::default(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Reflect)]
pub struct Lungs {
    pub left: Lung,
    pub right: Lung,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Reflect)]
pub struct Stomach {
    pub condition: Percent,
    pub capacity: Milliliters,
    pub contents: Milliliters,
}

impl Default for Stomach {
    fn default() -> Self {
        Self {
            condition: Percent::default(),
            capacity: Milliliters::new(1_500.0),
            contents: Milliliters::default(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Reflect)]
pub struct Liver {
    pub condition: Percent,
    pub function: Percent,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Reflect)]
pub struct Kidney {
    pub condition: Percent,
    pub filtration_rate: MillilitersPerMinute,
}

impl Default for Kidney {
    fn default() -> Self {
        Self {
            condition: Percent::default(),
            filtration_rate: MillilitersPerMinute::new(62.5),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Reflect)]
pub struct Kidneys {
    pub left: Kidney,
    pub right: Kidney,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Reflect)]
pub struct Intestines {
    pub condition: Percent,
    pub length: Meters,
    pub fullness: Percent,
}

impl Default for Intestines {
    fn default() -> Self {
        Self {
            condition: Percent::default(),
            length: Meters::new(5.0),
            fullness: Percent::new(0.0),
        }
    }
}

#[derive(Component, Debug, Clone, Default, PartialEq, Serialize, Deserialize, Reflect)]
#[reflect(Component)]
pub struct Torso {
    pub heart: Heart,
    pub lungs: Lungs,
    pub stomach: Stomach,
    pub liver: Liver,
    pub kidneys: Kidneys,
    pub intestines: Intestines,
}
