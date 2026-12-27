//! 每个人物自己的认知状态。服务端内部使用，客户端只收到当前体验的投影。
use crate::organism::{Confidence, Timestamp};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

mod knowledge;
pub use knowledge::*;

#[derive(Bundle, Default)]
pub struct CognitiveBrain {
    pub recognition: Recognition,
    pub knowledge: Knowledge,
    pub learning: Learning,
    pub emotions: EmotionalMemory,
    pub recall: Recall,
    pub reasoning: Reasoning,
    pub beliefs: Beliefs,
}

/// 仅在一个观察者的一段连续观察中有效。内部体验可以没有对应的世界实体。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PerceptId {
    Observed(u64),
    Imagined(u64),
}

/// 感知或回忆提供的特征，不能用真实对象编号作为辨认依据。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Reflect)]
pub enum Cue {
    Stimulus(Stimulus),
    Pattern(Pattern),
    Word(String),
    Appearance(String),
    Voice(String),
    Testimony(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Percept {
    /// 只描述已经感知到的局部，不能将未见的部分补全。
    pub description: String,
    /// 同一线索只保留一份当前辨认质量。
    pub cues: BTreeMap<Cue, Confidence>,
}

#[derive(Component, Debug, Default)]
pub struct Recognition(pub BTreeMap<PerceptId, Percept>);

#[derive(Debug, Clone, PartialEq)]
pub struct Hypothesis {
    pub label: String,
    pub confidence: Confidence,
    pub basis: Cue,
    pub source: KnowledgeSource,
}

/// 保留相互竞争的解释，避免同分时根据容器遍历顺序认人。
#[derive(Component, Debug, Default, PartialEq)]
pub struct Reasoning(pub BTreeMap<PerceptId, Vec<Hypothesis>>);

#[derive(Debug, Clone, PartialEq)]
pub struct Belief {
    pub description: String,
    pub judgment: Option<Hypothesis>,
    /// 该判断最初形成的世界步。修正时保留旧版本。
    pub since: Timestamp,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PastBelief {
    pub percept: PerceptId,
    pub belief: Belief,
    pub until: Timestamp,
}

/// 仅供服务端检查判断变化。人物回想时只能读取仍保有的 Memory。
#[derive(Component, Debug, Default, PartialEq)]
pub struct Beliefs {
    pub current: BTreeMap<PerceptId, Belief>,
    pub history: VecDeque<PastBelief>,
}
