//! 语义知识独立于个人经历。一个特征可以对应多个解释，同一个解释可以有不同来源。
use super::Cue;
use crate::organism::{Confidence, Percent};
use bevy::prelude::{Component, Reflect};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KnowledgeSource {
    Innate,
    Initial,
    Experience,
    Teaching,
    Inference,
    SpecialAbility,
}

/// 感知系统能提供的基础刺激，与物品编号和身份无关。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Reflect)]
pub enum Stimulus {
    Brightness,
    Darkness,
    Motion,
    RapidApproach,
}

/// 只描述感知到的组合特征。同一种形状在现实中可能对应多种对象。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Reflect)]
pub enum Pattern {
    UprightHumanOutline,
    PalmWithFingers,
    RoundFruitWithStem,
    NarrowMetalBand,
    RoughHardLump,
    TrunkWithLeaves,
    FlickeringFlame,
    ClearFlowingLiquid,
}

/// 由服务端的交互系统提交一次。持续注视、回想和猜测不会自动生成新经历。
#[derive(Debug)]
pub struct Experience {
    pub description: String,
    pub cue: Cue,
    pub consequence: Option<(String, Confidence)>,
    pub fright: Percent,
}

#[derive(Component, Debug, Default)]
pub struct Learning(pub Vec<Experience>);

/// 条件反应与事件经过、能够说出的知识分别保存。
#[derive(Component, Debug, Default, PartialEq)]
pub struct EmotionalMemory {
    pub fears: BTreeMap<Cue, Percent>,
}

/// 当前被线索唤起的感受。不要把回想再次写回感知或学习队列。
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Recall {
    pub reminders: Vec<String>,
    pub fear: Percent,
}

impl Default for Recall {
    fn default() -> Self {
        Self {
            reminders: Vec::new(),
            fear: Percent::new(0.),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Meaning {
    Identity,
    Consequence,
}

/// 一层可撤销的推理依据。引用人物自己的知识，不保存世界中的对象编号。
#[derive(Debug, Clone, PartialEq)]
pub struct Premise {
    pub cue: Cue,
    pub label: String,
    pub source: KnowledgeSource,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Association {
    pub label: String,
    pub source: KnowledgeSource,
    pub strength: Confidence,
    pub meaning: Meaning,
    premise: Option<Premise>,
    rehearsed: bool,
}

#[derive(Component, Debug, Clone, PartialEq)]
pub struct Knowledge {
    associations: BTreeMap<Cue, Vec<Association>>,
}

impl Default for Knowledge {
    fn default() -> Self {
        let mut knowledge = Self {
            associations: BTreeMap::new(),
        };
        for (stimulus, label, strength) in [
            (Stimulus::Brightness, "light", 100.),
            (Stimulus::Darkness, "darkness", 100.),
            (Stimulus::Motion, "movement", 95.),
            (Stimulus::RapidApproach, "danger", 75.),
        ] {
            knowledge.learn(
                Cue::Stimulus(stimulus),
                label,
                KnowledgeSource::Innate,
                Confidence::new(strength),
            );
        }
        // 初始词义与外观分开。听到“苹果”不等于看到苹果，更不会凭空产生吃过苹果的经历。
        for (pattern, label, strength) in [
            (Pattern::UprightHumanOutline, "person", 95.),
            (Pattern::PalmWithFingers, "hand", 98.),
            (Pattern::RoundFruitWithStem, "apple", 90.),
            (Pattern::NarrowMetalBand, "ring", 90.),
            (Pattern::RoughHardLump, "stone", 87.),
            (Pattern::TrunkWithLeaves, "tree", 95.),
            (Pattern::FlickeringFlame, "fire", 95.),
            (Pattern::ClearFlowingLiquid, "water", 90.),
        ] {
            knowledge.learn(
                Cue::Pattern(pattern),
                label,
                KnowledgeSource::Initial,
                Confidence::new(strength),
            );
            knowledge.learn(
                Cue::Word(label.into()),
                label,
                KnowledgeSource::Initial,
                Confidence::new(100.),
            );
        }
        knowledge
    }
}

impl Knowledge {
    pub fn associations(&self, cue: &Cue) -> &[Association] {
        self.associations.get(cue).map_or(&[], Vec::as_slice)
    }

    /// 同一线索、解释与来源只保留一份，可上调或下调。其他来源独立保留。
    pub fn learn(&mut self, cue: Cue, label: &str, source: KnowledgeSource, strength: Confidence) {
        self.associate(cue, label, source, strength, Meaning::Identity);
    }

    /// 一次明确的传授。听懂程度和对来源的信赖共同限制把握。
    pub fn teach(&mut self, cue: Cue, label: &str, comprehension: Confidence, trust: Confidence) {
        self.learn(
            cue,
            label,
            KnowledgeSource::Teaching,
            Confidence::new(comprehension.value() * trust.value() / 100.),
        );
    }

    /// 明确复习只延缓一次衰减，不会因反复相信自己的猜测而增加可信度。
    pub fn rehearse(&mut self, cue: &Cue, label: &str) {
        if let Some(entries) = self.associations.get_mut(cue) {
            for entry in entries {
                if entry.source == KnowledgeSource::Teaching && entry.label == label {
                    entry.rehearsed = true;
                }
            }
        }
    }

    pub fn infer(&mut self, cue: Cue, label: &str, strength: Confidence, premise: Premise) {
        self.associate(
            cue,
            label,
            KnowledgeSource::Inference,
            strength,
            Meaning::Identity,
        )
        .premise = Some(premise);
    }

    /// 推断不能强于它引用的直接依据。暂不允许推断之间相互证明。
    pub fn effective_strength(&self, entry: &Association) -> Confidence {
        let Some(premise) = &entry.premise else {
            return entry.strength;
        };
        self.associations(&premise.cue)
            .iter()
            .find(|a| {
                a.meaning == Meaning::Identity
                    && a.source != KnowledgeSource::Inference
                    && a.source == premise.source
                    && a.label == premise.label
            })
            .map_or_else(Confidence::default, |a| {
                Confidence::new(a.strength.value().min(entry.strength.value()))
            })
    }

    /// “狗可能咬人”可以被想起，但不能用来称呼眼前的对象。
    pub fn learn_consequence(&mut self, cue: Cue, lesson: &str, strength: Confidence) {
        self.associate(
            cue,
            lesson,
            KnowledgeSource::Experience,
            strength,
            Meaning::Consequence,
        );
    }

    fn associate(
        &mut self,
        cue: Cue,
        label: &str,
        source: KnowledgeSource,
        strength: Confidence,
        meaning: Meaning,
    ) -> &mut Association {
        let entries = self.associations.entry(cue).or_default();
        let index = entries
            .iter()
            .position(|a| a.label == label && a.source == source && a.meaning == meaning);
        let updated = Association {
            label: label.into(),
            source,
            strength,
            meaning,
            premise: None,
            rehearsed: false,
        };
        if let Some(index) = index {
            entries[index] = updated;
            &mut entries[index]
        } else {
            entries.push_mut(updated)
        }
    }

    /// 每个世界日结算一次。初始知识保留基础辨认能力，先天反应和能力另有规则。
    pub fn fade_day(&mut self) {
        self.associations.retain(|_, entries| {
            entries.retain_mut(|entry| {
                if std::mem::take(&mut entry.rehearsed) {
                    return true;
                }
                let (loss, floor): (f32, f32) = match entry.source {
                    KnowledgeSource::Innate | KnowledgeSource::SpecialAbility => return true,
                    KnowledgeSource::Initial => (1., 80.),
                    KnowledgeSource::Experience => (2., 0.),
                    KnowledgeSource::Teaching => (4., 0.),
                    KnowledgeSource::Inference => (8., 0.),
                };
                let old = entry.strength.value();
                entry.strength = Confidence::new((old - loss).max(floor.min(old)));
                entry.strength.value() > 0.
            });
            !entries.is_empty()
        });
    }

    /// 例如撤回一条转述时，不能一并删除亲身经历提供的依据。
    pub fn withdraw(&mut self, cue: &Cue, label: &str, source: KnowledgeSource) {
        if let Some(entries) = self.associations.get_mut(cue) {
            entries.retain(|a| a.label != label || a.source != source);
            if entries.is_empty() {
                self.associations.remove(cue);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_person_has_only_innate_and_initial_associations() {
        let knowledge = Knowledge::default();
        for (cue, entries) in &knowledge.associations {
            let source = match cue {
                Cue::Stimulus(_) => KnowledgeSource::Innate,
                Cue::Pattern(_) | Cue::Word(_) => KnowledgeSource::Initial,
                _ => panic!("unexpected personal cue: {cue:?}"),
            };
            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].source, source);
        }
    }

    #[test]
    fn repeated_teaching_replaces_only_its_own_strength() {
        let mut knowledge = Knowledge::default();
        let cue = Cue::Appearance("silver ring".into());
        knowledge.learn(
            cue.clone(),
            "Lin",
            KnowledgeSource::Experience,
            Confidence::new(62.),
        );
        for strength in [95., 40., 40.] {
            knowledge.learn(
                cue.clone(),
                "Lin",
                KnowledgeSource::Teaching,
                Confidence::new(strength),
            );
        }
        let entries = knowledge.associations(&cue);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[1].strength.value(), 40.);
        knowledge.withdraw(&cue, "Lin", KnowledgeSource::Teaching);
        assert_eq!(knowledge.associations(&cue).len(), 1);
        assert_eq!(
            knowledge.associations(&cue)[0].source,
            KnowledgeSource::Experience
        );
        assert_eq!(knowledge.associations(&cue)[0].strength.value(), 62.);
    }

    #[test]
    fn decay_and_deliberate_rehearsal_respect_independent_sources() {
        use KnowledgeSource::*;
        let mut knowledge = Knowledge::default();
        let cue = Cue::Voice("greeting".into());
        for source in [Experience, Teaching, Inference, SpecialAbility] {
            knowledge.learn(cue.clone(), "Lin", source, Confidence::new(90.));
        }
        for _ in 0..64 {
            knowledge.rehearse(&cue, "Lin");
        }
        let scores = |k: &Knowledge| {
            k.associations(&cue)
                .iter()
                .map(|a| a.strength.value())
                .collect::<Vec<_>>()
        };
        knowledge.fade_day();
        assert_eq!(scores(&knowledge), [88., 90., 82., 90.]);
        knowledge.fade_day();
        assert_eq!(scores(&knowledge), [86., 86., 74., 90.]);
        for _ in 0..100 {
            knowledge.fade_day();
        }
        assert_eq!(scores(&knowledge), [90.]);
        assert_eq!(
            knowledge.associations(&Cue::Stimulus(Stimulus::Motion))[0]
                .strength
                .value(),
            95.
        );
        assert_eq!(
            knowledge.associations(&Cue::Pattern(Pattern::RoundFruitWithStem))[0]
                .strength
                .value(),
            80.
        );
    }
}
