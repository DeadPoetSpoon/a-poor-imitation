//! 感知结果和记忆。感官的物理能力由各自的器官保存。
use crate::{ObjectId, organism::units::*};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Bundle, Default)]
pub struct PerceptiveBrain {
    pub vision: Vision,
    pub hearing: Hearing,
    pub interoception: Interoception,
    pub memory: Memory,
}

#[derive(Component, Debug, Clone, PartialEq, Serialize, Deserialize, Reflect)]
#[reflect(Component)]
pub struct Vision {
    pub visible_targets: Vec<ObjectId>,
    pub focused_target: Option<ObjectId>,
    pub perceived_brightness: Percent,
}

impl Default for Vision {
    fn default() -> Self {
        Self {
            visible_targets: Vec::new(),
            focused_target: None,
            perceived_brightness: Percent::new(0.0),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Reflect)]
pub struct PerceivedSound {
    /// 未辨认出人物来源的声音保留为 None。
    pub source: Option<ObjectId>,
    pub loudness: Percent,
    pub focused: bool,
}

#[derive(Component, Debug, Clone, Default, PartialEq, Serialize, Deserialize, Reflect)]
#[reflect(Component)]
pub struct Hearing {
    pub perceived_sounds: Vec<PerceivedSound>,
}

/// 主观感觉强度。体温、能量储备等客观数据由 Physiology 保存。
#[derive(Component, Debug, Clone, PartialEq, Serialize, Deserialize, Reflect)]
#[reflect(Component)]
pub struct Interoception {
    pub hunger: Percent,
    pub thirst: Percent,
    pub breathlessness: Percent,
    pub pain: Percent,
    pub cold: Percent,
    pub heat: Percent,
    pub sleepiness: Percent,
}

impl Default for Interoception {
    fn default() -> Self {
        let none = Percent::new(0.0);
        Self {
            hunger: none,
            thirst: none,
            breathlessness: none,
            pain: none,
            cold: none,
            heat: none,
            sleepiness: none,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, Reflect)]
pub enum MemoryTag {
    #[default]
    Identity,
    Location,
    Movement,
    Sound,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Reflect)]
pub enum MemoryContent {
    Object {
        target: ObjectId,
        tag: MemoryTag,
    },
    /// 保留当时所见和当时的解释，不需要对应世界中的真实对象。
    Episode(crate::protocol::Impression),
    /// 有明确后果的亲身经历。线索只用于唤起当时经过。
    Experience {
        cue: super::Cue,
        description: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Reflect)]
pub struct MemoryEntry {
    pub content: MemoryContent,
    pub strength: Percent,
    pub timestamp: Timestamp,
}

#[derive(Component, Debug, Clone, PartialEq, Serialize, Deserialize, Reflect)]
#[reflect(Component)]
pub struct Memory {
    pub capacity: u16,
    pub entries: Vec<MemoryEntry>,
}

impl Memory {
    pub const DEFAULT_CAPACITY: u16 = 32;

    pub fn new(capacity: u16) -> Self {
        Self {
            capacity,
            entries: Vec::with_capacity(usize::from(capacity)),
        }
    }

    pub fn remember(&mut self, entry: MemoryEntry) {
        if self.capacity == 0 {
            return;
        }
        let capacity = usize::from(self.capacity);
        if self.entries.len() >= capacity {
            self.entries.drain(..=self.entries.len() - capacity);
        }
        self.entries.push(entry);
    }
}

impl Default for Memory {
    fn default() -> Self {
        Self::new(Self::DEFAULT_CAPACITY)
    }
}
