//! 只有 WorldStep 写入人物经历、长期反应及被线索唤起的回忆。
use super::THOUGHT;
use crate::simulation::Clock;
use base::organism::*;
use bevy::prelude::*;
use std::collections::BTreeSet;

/// 世界时整点结算。没有过完一个小时的经历不扣减。
pub fn fade(
    clock: Res<Clock>,
    mut minds: Query<(&mut Memory, &mut Knowledge, &mut EmotionalMemory)>,
) {
    let hour = clock.hour_ticks();
    let now = clock.step_end().0;
    for (mut memory, mut knowledge, mut emotions) in &mut minds {
        let due = |entry: &MemoryEntry| now.saturating_sub(entry.timestamp.0) >= hour;
        if memory.entries.iter().any(due) {
            memory.entries.retain_mut(|entry| {
                if due(entry) {
                    entry.strength = Percent::new(entry.strength.value() - 5.);
                }
                entry.strength.value() > 0.
            });
        }
        if now.is_multiple_of(hour * 24) {
            knowledge.fade_day();
            if !emotions.fears.is_empty() {
                emotions.fears.retain(|_, fear| {
                    *fear = Percent::new(fear.value() - 1.);
                    fear.value() > 0.
                });
            }
        }
    }
}

/// 一次经历可以留下三个独立结果。队列按世界步消费，暂停时不丢失。
pub fn learn(
    clock: Res<Clock>,
    mut minds: Query<
        (
            &mut Learning,
            &mut Memory,
            &mut Knowledge,
            &mut EmotionalMemory,
        ),
        Changed<Learning>,
    >,
) {
    for (mut learning, mut memory, mut knowledge, mut emotions) in &mut minds {
        if learning.0.is_empty() {
            continue;
        }
        for event in learning.0.drain(..) {
            memory.remember(MemoryEntry {
                content: MemoryContent::Experience {
                    cue: event.cue.clone(),
                    description: event.description,
                },
                strength: Percent::new(100.),
                timestamp: clock.step_end(),
            });
            if let Some((lesson, strength)) = event.consequence {
                knowledge.learn_consequence(event.cue.clone(), &lesson, strength);
            }
            if event.fright.value() > 0. {
                let response = emotions.fears.entry(event.cue).or_insert(Percent::new(0.));
                if event.fright.value() > response.value() {
                    *response = event.fright;
                }
            }
        }
    }
}

type RecallChanges = Or<(
    Changed<Recognition>,
    Changed<Knowledge>,
    Changed<Memory>,
    Changed<EmotionalMemory>,
)>;

/// 相同线索在视野里出现多次不叠加。没有玩家在线的人物也会产生反应。
pub fn recall(
    mut minds: Query<
        (
            &Recognition,
            &Knowledge,
            &Memory,
            &EmotionalMemory,
            &mut Recall,
        ),
        RecallChanges,
    >,
) {
    for (observations, knowledge, memory, emotions, mut recall) in &mut minds {
        let mut reminders = BTreeSet::new();
        let mut fear = 0_f32;
        for percept in observations.0.values() {
            for (cue, clarity) in &percept.cues {
                let scale = clarity.value() / 100.;
                if let Some(response) = emotions.fears.get(cue) {
                    fear = fear.max(response.value() * scale);
                }
                for entry in knowledge.associations(cue) {
                    if entry.meaning == Meaning::Consequence
                        && entry.strength.value() * scale >= THOUGHT
                    {
                        reminders.insert(entry.label.clone());
                    }
                }
                // 每条线索只唤起最近一段尚可回忆的经过。不能向 Beliefs.history 查询已遗忘的内容。
                for entry in memory.entries.iter().rev() {
                    if let MemoryContent::Experience {
                        cue: past,
                        description,
                    } = &entry.content
                        && past == cue
                        && entry.strength.value() * scale >= THOUGHT
                    {
                        reminders.insert(format!("I remember: {description}"));
                        break;
                    }
                }
            }
        }
        recall.set_if_neq(Recall {
            reminders: reminders.into_iter().collect(),
            fear: Percent::new(fear),
        });
    }
}
