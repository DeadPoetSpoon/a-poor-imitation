pub mod behavioral_brain;
pub mod decision_brain;
pub mod perceptive_brain;

pub use behavioral_brain::*;
use bevy::prelude::*;
pub use decision_brain::*;
pub use perceptive_brain::*;

#[derive(Bundle, Default)]
pub struct Brain {
    pub behavioral: BehavioralBrain,
    pub perceptive: PerceptiveBrain,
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
            target: ObjectId(target),
            tag: MemoryTag::Identity,
            strength: Percent::default(),
            timestamp: Timestamp(target),
        };

        memory.remember(entry(1));
        memory.remember(entry(2));
        memory.remember(entry(3));

        assert_eq!(memory.entries.len(), 2);
        assert_eq!(memory.entries[0].target, ObjectId(2));
        assert_eq!(memory.entries[1].target, ObjectId(3));
    }
}
