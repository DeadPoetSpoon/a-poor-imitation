//! 单项显示格式。分组、缩进与终端样式由调用方决定。
use std::fmt;

use crate::{
    HumanStatus, ObjectId, PersonPosition,
    general::{GeneralKind, GeneralName},
    organism::*,
};

impl fmt::Display for GeneralName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl fmt::Display for GeneralKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// 显示当前移动状态。归属 ID 可通过 owner 字段单独读取。
impl fmt::Display for HumanStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.moving { "Moving" } else { "Idle" })
    }
}

impl fmt::Display for Expression {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Neutral => "Neutral",
            Self::Happy => "Happy",
            Self::Sad => "Sad",
            Self::Angry => "Angry",
            Self::Surprised => "Surprised",
        })
    }
}

impl fmt::Display for HairColor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Black => "Black",
            Self::Brown => "Brown",
            Self::Blonde => "Blonde",
            Self::Red => "Red",
            Self::Gray => "Gray",
        })
    }
}

impl fmt::Display for MemoryTag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Identity => "Identity",
            Self::Location => "Location",
            Self::Movement => "Movement",
            Self::Sound => "Sound",
        })
    }
}

impl fmt::Display for ObjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Object #{}", self.0)
    }
}

impl fmt::Display for PersonPosition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({:.2}, {:.2}, {:.2})", self.x, self.y, self.z)
    }
}

impl fmt::Display for Breathing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} · {} · {}",
            self.respiratory_rate, self.tidal_volume, self.phase
        )
    }
}

impl fmt::Display for Locomotion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Direction ({:.2}, {:.2}) · Speed {}",
            self.direction.x, self.direction.y, self.speed
        )
    }
}

impl fmt::Display for Hearing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.perceived_sounds.len() {
            1 => f.write_str("1 sound"),
            n => write!(f, "{n} sounds"),
        }
    }
}

impl fmt::Display for AutonomicRegulation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Cardiac drive {} · Respiratory drive {}",
            self.cardiac_stimulation, self.respiratory_stimulation
        )
    }
}

impl fmt::Display for Interoception {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Hunger {} · Thirst {} · Breathlessness {} · Pain {} · Cold {} · Heat {} · Sleepiness {}",
            self.hunger,
            self.thirst,
            self.breathlessness,
            self.pain,
            self.cold,
            self.heat,
            self.sleepiness
        )
    }
}

impl fmt::Display for Circulation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Volume {} · BP {}/{} · Blood O₂ {}",
            self.blood_volume,
            self.systolic_pressure.value(),
            self.diastolic_pressure,
            self.oxygen_saturation
        )
    }
}

impl fmt::Display for Metabolism {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Reserve {} · Power {} · Glucose {}",
            self.energy_reserve, self.energy_expenditure, self.blood_glucose
        )
    }
}

impl fmt::Display for Hydration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Water {} · Sodium {}",
            self.body_water, self.serum_sodium
        )
    }
}

impl fmt::Display for Thermoregulation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Core {} · Target {}",
            self.core_temperature, self.target_temperature
        )
    }
}

impl fmt::Display for Fatigue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Physical {} · Mental {}", self.physical, self.mental)
    }
}

impl fmt::Display for LifeState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Alive => "Alive",
            Self::Dying => "Dying",
            Self::Dead => "Dead",
        })
    }
}

impl fmt::Display for Consciousness {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Awake => "Awake",
            Self::Sleeping => "Sleeping",
            Self::Unconscious => "Unconscious",
        })
    }
}

impl fmt::Display for BreathingPhase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Inhaling => "Inhaling",
            Self::Exhaling => "Exhaling",
            Self::Holding => "Holding",
        })
    }
}

impl fmt::Display for Vision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Visible ")?;
        if self.visible_targets.is_empty() {
            f.write_str("none")?;
        }
        for (index, id) in self.visible_targets.iter().enumerate() {
            if index > 0 {
                f.write_str(", ")?;
            }
            write!(f, "{id}")?;
        }
        f.write_str(" · Focus ")?;
        match self.focused_target {
            Some(id) => write!(f, "{id}")?,
            None => f.write_str("none")?,
        }
        write!(f, " · Brightness {}", self.perceived_brightness)
    }
}

impl fmt::Display for PerceivedSound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.source {
            Some(id) => write!(f, "{id}")?,
            None => f.write_str("Unknown source")?,
        }
        write!(f, " · Loudness {}", self.loudness)?;
        if self.focused {
            f.write_str(" · Focused")?;
        }
        Ok(())
    }
}

impl fmt::Display for Memory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} / {}", self.entries.len(), self.capacity)
    }
}

impl fmt::Display for MemoryEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.content {
            MemoryContent::Object { target, tag } => write!(f, "{target} · {tag}")?,
            MemoryContent::Episode(impression) => write!(f, "Episode · {impression}")?,
            MemoryContent::Experience { description, .. } => {
                write!(f, "Experience · {description}")?
            }
        }
        write!(f, " · Strength {} · Time {}", self.strength, self.timestamp)
    }
}

impl fmt::Display for Face {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Health {} · {}", self.condition, self.expression)
    }
}

impl fmt::Display for Eye {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Health {} · Acuity {} · FOV {}",
            self.condition, self.acuity, self.field_of_view
        )
    }
}

impl fmt::Display for Eyes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Left ({}) · Right ({})", self.left, self.right)
    }
}

impl fmt::Display for Ear {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Health {} · Sensitivity {} · {}–{}",
            self.condition,
            self.sensitivity,
            self.minimum_frequency.value(),
            self.maximum_frequency
        )
    }
}

impl fmt::Display for Ears {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Left ({}) · Right ({})", self.left, self.right)
    }
}

impl fmt::Display for Nose {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Health {} · Sensitivity {}",
            self.condition, self.sensitivity
        )
    }
}

impl fmt::Display for Mouth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Health {} · Jaw force {}",
            self.condition, self.jaw_force
        )
    }
}

impl fmt::Display for Hair {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Health {} · {} · {}",
            self.condition, self.color, self.length
        )
    }
}

impl fmt::Display for Heart {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Health {} · {} · Stroke volume {}",
            self.condition, self.rate, self.stroke_volume
        )
    }
}

impl fmt::Display for Lung {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Health {} · Capacity {} · Gas exchange {}",
            self.condition, self.capacity, self.gas_exchange_efficiency
        )
    }
}

impl fmt::Display for Lungs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Left ({}) · Right ({})", self.left, self.right)
    }
}

impl fmt::Display for Stomach {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Health {} · {} / {}",
            self.condition,
            self.contents.value(),
            self.capacity
        )
    }
}

impl fmt::Display for Liver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Health {} · Function {}", self.condition, self.function)
    }
}

impl fmt::Display for Kidney {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Health {} · Filtration {}",
            self.condition, self.filtration_rate
        )
    }
}

impl fmt::Display for Kidneys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Left ({}) · Right ({})", self.left, self.right)
    }
}

impl fmt::Display for Intestines {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Health {} · Length {} · Fullness {}",
            self.condition, self.length, self.fullness
        )
    }
}

impl fmt::Display for Hand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Health {} · Grip {} · Dexterity {}",
            self.condition, self.grip_strength, self.dexterity
        )
    }
}

impl fmt::Display for Foot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Health {} · Length {} · Balance {}",
            self.condition, self.length, self.balance
        )
    }
}
