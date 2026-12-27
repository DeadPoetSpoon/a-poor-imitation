//! 跨器官的身体状态。各组件独立同步，初始值仅用于模拟示例。
use super::units::*;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Bundle, Default)]
pub struct Physiology {
    pub circulation: Circulation,
    pub metabolism: Metabolism,
    pub hydration: Hydration,
    pub thermoregulation: Thermoregulation,
    pub fatigue: Fatigue,
    pub life_state: LifeState,
    pub consciousness: Consciousness,
}

#[derive(Component, Debug, Clone, PartialEq, Serialize, Deserialize, Reflect)]
#[reflect(Component)]
pub struct Circulation {
    pub blood_volume: Milliliters,
    pub systolic_pressure: MillimetersOfMercury,
    pub diastolic_pressure: MillimetersOfMercury,
    pub oxygen_saturation: Percent,
}

impl Default for Circulation {
    fn default() -> Self {
        Self {
            blood_volume: Milliliters::new(5000.0),
            systolic_pressure: MillimetersOfMercury::new(120.0),
            diastolic_pressure: MillimetersOfMercury::new(80.0),
            oxygen_saturation: Percent::new(98.0),
        }
    }
}

#[derive(Component, Debug, Clone, PartialEq, Serialize, Deserialize, Reflect)]
#[reflect(Component)]
pub struct Metabolism {
    /// 可用能量相对个体储备上限的比例。
    pub energy_reserve: Percent,
    pub energy_expenditure: Watts,
    pub blood_glucose: MillimolesPerLiter,
}

impl Default for Metabolism {
    fn default() -> Self {
        Self {
            energy_reserve: Percent::new(100.0),
            energy_expenditure: Watts::new(80.0),
            blood_glucose: MillimolesPerLiter::new(5.0),
        }
    }
}

#[derive(Component, Debug, Clone, PartialEq, Serialize, Deserialize, Reflect)]
#[reflect(Component)]
pub struct Hydration {
    pub body_water: Liters,
    pub serum_sodium: MillimolesPerLiter,
}

impl Default for Hydration {
    fn default() -> Self {
        Self {
            body_water: Liters::new(42.0),
            serum_sodium: MillimolesPerLiter::new(140.0),
        }
    }
}

#[derive(Component, Debug, Clone, Default, PartialEq, Serialize, Deserialize, Reflect)]
#[reflect(Component)]
pub struct Thermoregulation {
    pub core_temperature: DegreesCelsius,
    pub target_temperature: DegreesCelsius,
}

/// 生理负荷。感知脑单独保存主观的困倦等感受。
#[derive(Component, Debug, Clone, PartialEq, Serialize, Deserialize, Reflect)]
#[reflect(Component)]
pub struct Fatigue {
    pub physical: Percent,
    pub mental: Percent,
}

impl Default for Fatigue {
    fn default() -> Self {
        Self {
            physical: Percent::new(0.0),
            mental: Percent::new(0.0),
        }
    }
}

#[derive(
    Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, Reflect,
)]
#[reflect(Component)]
pub enum LifeState {
    #[default]
    Alive,
    Dying,
    Dead,
}

#[derive(
    Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, Reflect,
)]
#[reflect(Component)]
pub enum Consciousness {
    #[default]
    Awake,
    Sleeping,
    Unconscious,
}
