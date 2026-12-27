//! 行为执行和自主调节。刺激量表示相对于静息状态的额外驱动。
use crate::organism::units::*;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Bundle, Default)]
pub struct BehavioralBrain {
    pub breathing: Breathing,
    pub locomotion: Locomotion,
    pub autonomic: AutonomicRegulation,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, Reflect)]
pub enum BreathingPhase {
    #[default]
    Inhaling,
    Exhaling,
    Holding,
}

#[derive(Component, Debug, Clone, PartialEq, Serialize, Deserialize, Reflect)]
#[reflect(Component)]
pub struct AutonomicRegulation {
    pub cardiac_stimulation: Percent,
    pub respiratory_stimulation: Percent,
}

impl Default for AutonomicRegulation {
    fn default() -> Self {
        Self {
            cardiac_stimulation: Percent::new(0.0),
            respiratory_stimulation: Percent::new(0.0),
        }
    }
}

#[derive(Component, Debug, Clone, PartialEq, Serialize, Deserialize, Reflect)]
#[reflect(Component)]
pub struct Breathing {
    pub respiratory_rate: BreathsPerMinute,
    pub tidal_volume: Milliliters,
    pub phase: BreathingPhase,
}

impl Breathing {
    pub fn new(respiratory_rate: BreathsPerMinute, tidal_volume: Milliliters) -> Self {
        Self {
            respiratory_rate,
            tidal_volume,
            phase: BreathingPhase::default(),
        }
    }
}

impl Default for Breathing {
    fn default() -> Self {
        Self::new(BreathsPerMinute::new(12.0), Milliliters::new(500.0))
    }
}

#[derive(Component, Debug, Clone, PartialEq, Serialize, Deserialize, Reflect)]
#[reflect(Component)]
pub struct Locomotion {
    pub direction: Vec2,
    pub speed: MetersPerSecond,
}

impl Default for Locomotion {
    fn default() -> Self {
        Self {
            direction: Vec2::ZERO,
            speed: MetersPerSecond::default(),
        }
    }
}
