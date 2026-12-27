pub mod behavioral_brain;
pub mod cognitive_brain;
pub mod decision_brain;
pub mod perceptive_brain;

pub use behavioral_brain::*;
use bevy::prelude::*;
pub use cognitive_brain::*;
pub use decision_brain::*;
pub use perceptive_brain::*;

#[derive(Bundle, Default)]
pub struct Brain {
    pub behavioral: BehavioralBrain,
    pub perceptive: PerceptiveBrain,
    pub cognitive: CognitiveBrain,
    pub decision: DecisionBrain,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ObjectId,
        organism::{Percent, Timestamp},
    };

    #[test]
    fn memory_keeps_only_the_newest_entries() {
        let mut memory = Memory::new(2);
        let entry = |target| MemoryEntry {
            content: MemoryContent::Object {
                target: ObjectId(target),
                tag: MemoryTag::Identity,
            },
            strength: Percent::default(),
            timestamp: Timestamp(target),
        };

        memory.remember(entry(1));
        memory.remember(entry(2));
        memory.remember(entry(3));

        assert_eq!(memory.entries.len(), 2);
        assert_eq!(memory.entries, [entry(2), entry(3)]);
    }

    #[test]
    fn personal_memory_round_trips_without_a_real_object() {
        use crate::protocol::Impression;
        let mut memory = Memory::default();
        for content in [
            MemoryContent::Episode(Impression::Thought {
                description: "a voice".into(),
                guess: "Lin".into(),
            }),
            MemoryContent::Experience {
                cue: Cue::Pattern(Pattern::FlickeringFlame),
                description: "burnt my hand".into(),
            },
        ] {
            memory.remember(MemoryEntry {
                content,
                strength: Percent::new(70.),
                timestamp: Timestamp(23),
            });
        }
        let json = serde_json::to_string(&memory).unwrap();
        assert!(!json.contains("target"));
        assert_eq!(serde_json::from_str::<Memory>(&json).unwrap(), memory);
    }
}
