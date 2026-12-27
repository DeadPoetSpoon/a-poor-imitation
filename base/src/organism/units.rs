use crate::general::Bounded;
use bevy::prelude::Reflect;
use serde::{Deserialize, Serialize};
use std::fmt;

macro_rules! bounded_unit {
    ($name:ident, $min:expr, $max:expr, $default:expr, $suffix:literal) => {
        #[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Reflect)]
        pub struct $name(pub Bounded<f32>);

        impl $name {
            pub const MIN: f32 = $min;
            pub const MAX: f32 = $max;

            pub fn new(value: f32) -> Self {
                let value = if value.is_finite() { value } else { Self::MIN };
                Self(Bounded::new(value, Self::MIN, Self::MAX))
            }

            pub fn value(self) -> f32 {
                self.0.value()
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new($default)
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, concat!("{}", $suffix), self.value())
            }
        }
    };
}

bounded_unit!(BeatsPerMinute, 0.0, 300.0, 0.0, " bpm");
bounded_unit!(BreathsPerMinute, 0.0, 300.0, 0.0, " breaths/min");
bounded_unit!(Hertz, 0.0, 100_000.0, 0.0, " Hz");
bounded_unit!(Liters, 0.0, 300.0, 0.0, " L");
bounded_unit!(Watts, 0.0, 10_000.0, 0.0, " W");
bounded_unit!(MillimolesPerLiter, 0.0, 1_000.0, 0.0, " mmol/L");
bounded_unit!(DegreesCelsius, -273.15, 100.0, 37.0, " °C");
bounded_unit!(Milliliters, 0.0, 10_000.0, 0.0, " mL");
bounded_unit!(MillilitersPerMinute, 0.0, 100_000.0, 0.0, " mL/min");
bounded_unit!(Meters, 0.0, 100_000.0, 0.0, " m");
bounded_unit!(MetersPerSecond, 0.0, 1_000.0, 0.0, " m/s");
bounded_unit!(Millimeters, 0.0, 10_000.0, 0.0, " mm");
bounded_unit!(Newtons, 0.0, 10_000.0, 0.0, " N");
bounded_unit!(Percent, 0.0, 100.0, 100.0, "%");
bounded_unit!(Confidence, 0.0, 100.0, 0.0, "%");
bounded_unit!(Degrees, 0.0, 360.0, 0.0, "°");
bounded_unit!(MillimetersOfMercury, 0.0, 300.0, 0.0, " mmHg");

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, Reflect)]
pub struct Timestamp(pub u64);

impl fmt::Display for Timestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_show_only_the_current_value_and_suffix() {
        assert_eq!(BeatsPerMinute::new(72.0).to_string(), "72 bpm");
        assert_eq!(BreathsPerMinute::new(12.0).to_string(), "12 breaths/min");
        assert_eq!(Hertz::new(20.0).to_string(), "20 Hz");
        assert_eq!(Liters::new(42.0).to_string(), "42 L");
        assert_eq!(Watts::new(80.0).to_string(), "80 W");
        assert_eq!(MillimolesPerLiter::new(5.0).to_string(), "5 mmol/L");
        assert_eq!(DegreesCelsius::new(36.5).to_string(), "36.5 °C");
        assert_eq!(Milliliters::new(500.0).to_string(), "500 mL");
        assert_eq!(MillilitersPerMinute::new(125.0).to_string(), "125 mL/min");
        assert_eq!(Meters::new(0.26).to_string(), "0.26 m");
        assert_eq!(MetersPerSecond::new(1.5).to_string(), "1.5 m/s");
        assert_eq!(Millimeters::new(50.0).to_string(), "50 mm");
        assert_eq!(Newtons::new(0.0).to_string(), "0 N");
        assert_eq!(Percent::new(110.0).to_string(), "100%");
        assert_eq!(Degrees::new(360.0).to_string(), "360°");
        assert_eq!(MillimetersOfMercury::new(80.0).to_string(), "80 mmHg");
        assert_eq!(Timestamp(120).to_string(), "120");
    }

    #[test]
    fn bounded_units_clamp_to_their_ranges() {
        assert_eq!(Percent::new(-10.0).value(), 0.0);
        assert_eq!(Percent::new(120.0).value(), 100.0);
        assert_eq!(Meters::new(f32::NAN).value(), 0.0);
        assert_eq!(BeatsPerMinute::new(72.0).value(), 72.0);
    }

    #[test]
    fn timestamp_round_trips_through_serde() {
        let timestamp = Timestamp(42);
        let encoded = serde_json::to_string(&timestamp).expect("timestamp should serialize");
        let decoded: Timestamp =
            serde_json::from_str(&encoded).expect("timestamp should deserialize");
        assert_eq!(decoded, timestamp);
    }
}
