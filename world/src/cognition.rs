//! 人物从可感知的线索和个人知识形成判断。这里不查询目标实体或真实身份。
mod memory;
use crate::simulation::Clock;
use base::{organism::*, protocol::Impression};
use bevy::prelude::*;
pub use memory::{fade, learn, recall};
use std::collections::BTreeMap;

// 首版可调的游戏参数。分数表达主观把握，不代表统计正确率。
const THOUGHT: f32 = 40.;
const IDENTIFIED: f32 = 85.;
const MIN_LEAD: f32 = 15.;

fn candidates(percept: &Percept, knowledge: &Knowledge) -> Vec<Hypothesis> {
    let mut best = BTreeMap::new();
    for (cue, clarity) in &percept.cues {
        for entry in knowledge.associations(cue) {
            if entry.meaning != Meaning::Identity {
                continue;
            }
            let label = &entry.label;
            let strength = knowledge.effective_strength(entry);
            let score = Confidence::new(clarity.value() * strength.value() / 100.);
            // 同一解释取最强依据，避免用帧数和重复线索堆出确信。
            if score.value() > 0.
                && best
                    .get(label)
                    .is_none_or(|h: &Hypothesis| h.confidence.value() < score.value())
            {
                best.insert(
                    label,
                    Hypothesis {
                        label: label.clone(),
                        confidence: score,
                        basis: cue.clone(),
                        source: entry.source,
                    },
                );
            }
        }
    }
    let mut ranked: Vec<_> = best.into_values().collect();
    ranked.sort_by(|a, b| b.confidence.value().total_cmp(&a.confidence.value()));
    ranked
}

fn choose(ranked: &[Hypothesis]) -> Option<Hypothesis> {
    // “在移动”“是人”“可能是小林”可同时成立。只比较同一层次的竞争解释。
    // 个体辨认不可靠时退回种类，种类不明时仍能注意到运动或明暗。
    let level = |cue: &Cue| match cue {
        Cue::Stimulus(_) => 0,
        Cue::Pattern(_) | Cue::Word(_) => 1,
        Cue::Appearance(_) | Cue::Voice(_) | Cue::Testimony(_) => 2,
    };
    for priority in (0..=2).rev() {
        let mut choices = ranked.iter().filter(|h| level(&h.basis) == priority);
        let Some(first) = choices.next() else {
            continue;
        };
        if first.confidence.value() >= THOUGHT
            && choices.next().is_none_or(|second| {
                first.confidence.value() - second.confidence.value() >= MIN_LEAD
            })
        {
            return Some(first.clone());
        }
    }
    None
}

fn present(belief: &Belief) -> Impression {
    let description = belief.description.clone();
    match &belief.judgment {
        Some(h) if h.confidence.value() >= IDENTIFIED => Impression::Identified {
            description,
            label: h.label.clone(),
        },
        Some(h) if h.confidence.value() >= THOUGHT => Impression::Thought {
            description,
            guess: h.label.clone(),
        },
        _ => Impression::Unidentified(description),
    }
}

pub fn impressions(beliefs: &Beliefs) -> Vec<Impression> {
    beliefs.current.values().map(present).collect()
}

type NewEvidence = Or<(Changed<Recognition>, Changed<Knowledge>)>;

pub fn reason(
    clock: Res<Clock>,
    mut minds: Query<
        (
            &Recognition,
            &Knowledge,
            &mut Reasoning,
            &mut Beliefs,
            &mut Memory,
        ),
        NewEvidence,
    >,
) {
    let now = clock.step_end();
    for (observations, knowledge, mut reasoning, mut beliefs, mut memory) in &mut minds {
        let mut ranked = Reasoning::default();
        let mut next = BTreeMap::new();
        for (&id, percept) in &observations.0 {
            let options = candidates(percept, knowledge);
            let mut updated = Belief {
                description: percept.description.clone(),
                judgment: choose(&options),
                since: now,
            };
            // 分数细微波动时更新当前依据，避免重复记录相同的主观经历。
            if let Some(old) = beliefs.current.get(&id)
                && present(old) == present(&updated)
            {
                updated.since = old.since;
            }
            next.insert(id, updated);
            ranked.0.insert(id, options);
        }
        reasoning.set_if_neq(ranked);
        if beliefs.current == next {
            continue;
        }
        let previous = std::mem::replace(&mut beliefs.current, next);
        for (percept, belief) in previous {
            if beliefs
                .current
                .get(&percept)
                .is_some_and(|new| new.since == belief.since)
            {
                continue;
            }
            // 回忆只保存当时体验，既不记录世界编号，也不把猜测当成新的证据。
            memory.remember(MemoryEntry {
                content: MemoryContent::Episode(present(&belief)),
                strength: Percent::new(100.),
                timestamp: Timestamp(now.0 - 1),
            });
            if beliefs.history.len() >= usize::from(Memory::DEFAULT_CAPACITY) {
                beliefs.history.pop_front();
            }
            beliefs.history.push_back(PastBelief {
                percept,
                belief,
                until: now,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        config::Config,
        simulation::{SimulationPlugin, advance},
    };
    use base::general::{GeneralKind, GeneralName};
    use std::time::Duration;

    const HAND: PerceptId = PerceptId::Observed(1);

    fn ring() -> Cue {
        Cue::Appearance("silver ring".into())
    }

    fn scene() -> App {
        let mut app = App::new();
        let mut time = Time::<Real>::default();
        time.advance_by(Duration::from_secs_f64(1. / 64.));
        app.insert_resource(time)
            .insert_resource(Config::parse("[world]").unwrap())
            .add_plugins(SimulationPlugin);
        app
    }

    fn observer(world: &mut World, name: &str, strength: f32) -> Entity {
        let mut human = Human::new(GeneralName("Witness".into()), GeneralKind::HUMAN);
        let mind = &mut human.brain.cognitive;
        mind.recognition.0.insert(
            HAND,
            Percept {
                description: "a hand with a ring".into(),
                cues: BTreeMap::from([(ring(), Confidence::new(100.))]),
            },
        );
        mind.knowledge.learn(
            ring(),
            name,
            KnowledgeSource::Experience,
            Confidence::new(strength),
        );
        world.spawn(human).id()
    }

    fn experience(world: &World, id: Entity) -> Vec<Impression> {
        impressions(world.get::<Beliefs>(id).unwrap())
    }

    #[test]
    fn common_patterns_work_without_personal_experiences() {
        let mut app = scene();
        let world = app.world_mut();
        let human = Human::new(GeneralName("Witness".into()), GeneralKind::HUMAN);
        let id = world.spawn(human).id();
        let fruit = Cue::Pattern(Pattern::RoundFruitWithStem);
        let subject = PerceptId::Observed(8);
        world.get_mut::<Recognition>(id).unwrap().0.insert(
            subject,
            Percept {
                description: "round fruit with a stem".into(),
                cues: BTreeMap::from([(fruit.clone(), Confidence::new(100.))]),
            },
        );
        advance(world);
        assert_eq!(
            experience(world, id)[0].to_string(),
            "apple — round fruit with a stem"
        );
        let beliefs = world.get::<Beliefs>(id).unwrap();
        assert_eq!(
            beliefs.current[&subject].judgment.as_ref().unwrap().source,
            KnowledgeSource::Initial
        );
        assert!(world.get::<Memory>(id).unwrap().entries.is_empty());
        world
            .get_mut::<Recognition>(id)
            .unwrap()
            .0
            .get_mut(&subject)
            .unwrap()
            .cues
            .insert(fruit, Confidence::new(60.));
        advance(world);
        assert!(matches!(
            experience(world, id)[0],
            Impression::Thought { .. }
        ));
    }

    #[test]
    fn learning_is_individual_and_ambiguous_identity_falls_back_to_kind() {
        let mut app = scene();
        let world = app.world_mut();
        let mut generator = crate::generation::Generator::new(42);
        let mut spawn = || {
            let (mut person, _) = generator.generate(&default());
            person.brain.cognitive.recognition.0.insert(
                HAND,
                Percept {
                    description: "a moving silhouette".into(),
                    cues: BTreeMap::from([
                        (Cue::Stimulus(Stimulus::Motion), Confidence::new(100.)),
                        (
                            Cue::Pattern(Pattern::UprightHumanOutline),
                            Confidence::new(100.),
                        ),
                        (ring(), Confidence::new(100.)),
                    ]),
                },
            );
            world.spawn(person).id()
        };
        let a = spawn();
        let b = spawn();
        advance(world);
        assert_eq!(
            experience(world, a)[0].to_string(),
            "person — a moving silhouette"
        );
        world.get_mut::<Knowledge>(a).unwrap().learn(
            ring(),
            "Ming",
            KnowledgeSource::Teaching,
            Confidence::new(70.),
        );
        advance(world);
        assert!(matches!(
            experience(world, a)[0],
            Impression::Thought { .. }
        ));
        assert_eq!(
            experience(world, b)[0].to_string(),
            "person — a moving silhouette"
        );
        world.get_mut::<Knowledge>(a).unwrap().learn(
            ring(),
            "Lin",
            KnowledgeSource::Inference,
            Confidence::new(75.),
        );
        advance(world);
        assert_eq!(experience(world, a), experience(world, b));
        world.get_mut::<Knowledge>(a).unwrap().learn(
            ring(),
            "Lin",
            KnowledgeSource::SpecialAbility,
            Confidence::new(95.),
        );
        advance(world);
        let beliefs = world.get::<Beliefs>(a).unwrap();
        assert_eq!(
            beliefs.current[&HAND].judgment.as_ref().unwrap().source,
            KnowledgeSource::SpecialAbility
        );
        assert_eq!(
            experience(world, a)[0].to_string(),
            "Lin — a moving silhouette"
        );
        world.get_mut::<Knowledge>(a).unwrap().withdraw(
            &ring(),
            "Lin",
            KnowledgeSource::SpecialAbility,
        );
        advance(world);
        assert_eq!(experience(world, a), experience(world, b));
        assert!(
            world
                .get::<Knowledge>(b)
                .unwrap()
                .associations(&ring())
                .is_empty()
        );
    }

    #[test]
    fn subjective_confidence_is_bounded_and_controls_presentation() {
        let mut app = scene();
        let world = app.world_mut();
        let a = observer(world, "Ming", 100.);
        for (clarity, expected) in [
            (f32::NAN, "a hand with a ring"),
            (-1., "a hand with a ring"),
            (39., "a hand with a ring"),
            (40., "a hand with a ring — Could it be Ming?"),
            (84., "a hand with a ring — Could it be Ming?"),
            (85., "Ming — a hand with a ring"),
            (110., "Ming — a hand with a ring"),
        ] {
            world
                .get_mut::<Recognition>(a)
                .unwrap()
                .0
                .get_mut(&HAND)
                .unwrap()
                .cues
                .insert(ring(), Confidence::new(clarity));
            advance(world);
            assert_eq!(experience(world, a)[0].to_string(), expected);
        }
        assert_eq!(world.get::<Beliefs>(a).unwrap().history.len(), 2);
    }

    #[test]
    fn same_ring_different_people_can_disagree_and_revise_without_rewriting_history() {
        let mut app = scene();
        let world = app.world_mut();
        let a = observer(world, "Ming", 92.);
        let b = observer(world, "Lin", 65.);
        advance(world);
        assert_eq!(
            experience(world, a)[0].to_string(),
            "Ming — a hand with a ring"
        );
        assert_eq!(
            experience(world, b)[0].to_string(),
            "a hand with a ring — Could it be Lin?"
        );
        // 即使反复写回同一线索也不增强认同，不产生新经历。
        for _ in 0..64 {
            world.get_mut::<Recognition>(a).unwrap().set_changed();
            advance(world);
        }
        let beliefs = world.get::<Beliefs>(a).unwrap();
        assert_eq!(
            beliefs.current[&HAND]
                .judgment
                .as_ref()
                .unwrap()
                .confidence
                .value(),
            92.
        );
        assert!(beliefs.history.is_empty());
        // 戒指不再可见，转过墙角后，同一段观察里出现了更清楚的脸。
        let face = Cue::Appearance("familiar face".into());
        world.get_mut::<Knowledge>(a).unwrap().learn(
            face.clone(),
            "Lin",
            KnowledgeSource::Experience,
            Confidence::new(97.),
        );
        world.get_mut::<Recognition>(a).unwrap().0.insert(
            HAND,
            Percept {
                description: "a familiar face".into(),
                cues: BTreeMap::from([(face, Confidence::new(100.))]),
            },
        );
        world.resource_mut::<Clock>().paused = true;
        advance(world);
        assert_eq!(
            experience(world, a)[0].to_string(),
            "Ming — a hand with a ring"
        );
        world.resource_mut::<Clock>().paused = false;
        advance(world);
        assert_eq!(experience(world, a)[0].to_string(), "Lin — a familiar face");
        assert!(matches!(
            experience(world, b)[0],
            Impression::Thought { .. }
        ));
        let beliefs = world.get::<Beliefs>(a).unwrap();
        assert_eq!(beliefs.history.len(), 1);
        let past = beliefs.history[0].clone();
        assert_eq!(past.belief.since, Timestamp(1));
        assert_eq!(past.until, Timestamp(66));
        assert_eq!(
            present(&past.belief).to_string(),
            "Ming — a hand with a ring"
        );
        world.get_mut::<Recognition>(a).unwrap().0.clear();
        advance(world);
        assert!(experience(world, a).is_empty());
        assert_eq!(world.get::<Beliefs>(a).unwrap().history.len(), 2);
        let memory = world.get::<Memory>(a).unwrap();
        assert_eq!(memory.entries.len(), 2);
        assert_eq!(memory.entries[0].timestamp, Timestamp(65));
        assert_eq!(memory.entries[1].timestamp, Timestamp(66));
        assert_eq!(
            memory.entries[0].content,
            MemoryContent::Episode(present(&past.belief))
        );
        assert!(memory.entries[1].to_string().contains("Lin"));
        // 容量淘汰与判断历史完全分开，旧记录不会重新进入人物的回忆。
        world.get_mut::<Memory>(a).unwrap().entries.clear();
        advance(world);
        assert!(world.get::<Memory>(a).unwrap().entries.is_empty());
        assert!(world.get::<Recall>(a).unwrap().reminders.is_empty());
        assert_eq!(world.get::<Beliefs>(a).unwrap().history.len(), 2);
    }

    #[test]
    fn competing_guesses_and_low_clarity_do_not_disclose_names() {
        let mut app = scene();
        let world = app.world_mut();
        let a = observer(world, "Ming", 95.);
        world.get_mut::<Knowledge>(a).unwrap().learn(
            ring(),
            "Lin",
            KnowledgeSource::Teaching,
            Confidence::new(95.),
        );
        advance(world);
        assert!(matches!(
            experience(world, a)[0],
            Impression::Unidentified(_)
        ));
        assert_eq!(world.get::<Reasoning>(a).unwrap().0[&HAND].len(), 2);
        world
            .get_mut::<Knowledge>(a)
            .unwrap()
            .withdraw(&ring(), "Lin", KnowledgeSource::Teaching);
        world
            .get_mut::<Recognition>(a)
            .unwrap()
            .0
            .get_mut(&HAND)
            .unwrap()
            .cues
            .insert(ring(), Confidence::new(25.));
        advance(world);
        assert_eq!(experience(world, a)[0].to_string(), "a hand with a ring");
    }

    #[test]
    fn an_imagined_percept_has_no_world_entity_or_special_client_label() {
        let mut app = scene();
        let world = app.world_mut();
        let a = observer(world, "Ming", 90.);
        let b = observer(world, "Ming", 90.);
        let mut observed = world.get_mut::<Recognition>(b).unwrap();
        let phantom = observed.0.remove(&HAND).unwrap();
        observed.0.insert(PerceptId::Imagined(1), phantom);
        let count = world.entity_count();
        advance(world);
        assert_eq!(world.entity_count(), count);
        assert_eq!(experience(world, a), experience(world, b));
        assert_eq!(experience(world, b).len(), 1);
        assert!(world.get::<Vision>(b).unwrap().visible_targets.is_empty());
        assert!(world.get::<Beliefs>(a).unwrap().current.contains_key(&HAND));
    }

    #[test]
    fn inference_tracks_its_premise_without_rewriting_old_episodes() {
        let mut app = scene();
        let world = app.world_mut();
        let id = observer(world, "Ming", 0.);
        let face = Cue::Appearance("familiar face".into());
        let mut knowledge = world.get_mut::<Knowledge>(id).unwrap();
        knowledge.teach(
            face.clone(),
            "Lin",
            Confidence::new(80.),
            Confidence::new(75.),
        );
        knowledge.infer(
            ring(),
            "Lin",
            Confidence::new(98.),
            Premise {
                cue: face.clone(),
                label: "Lin".into(),
                source: KnowledgeSource::Teaching,
            },
        );
        advance(world);
        assert_eq!(
            world.get::<Reasoning>(id).unwrap().0[&HAND][0]
                .confidence
                .value(),
            60.
        );
        assert!(matches!(
            experience(world, id)[0],
            Impression::Thought { .. }
        ));
        world
            .get_mut::<Knowledge>(id)
            .unwrap()
            .withdraw(&face, "Lin", KnowledgeSource::Teaching);
        advance(world);
        assert!(matches!(
            experience(world, id)[0],
            Impression::Unidentified(_)
        ));
        let memory = world.get::<Memory>(id).unwrap();
        assert_eq!(memory.entries.len(), 1);
        assert!(
            matches!(&memory.entries[0].content, MemoryContent::Episode(Impression::Thought {guess, ..}) if guess == "Lin")
        );
    }
}
