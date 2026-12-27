pub mod body;
pub mod brain;
pub mod physiology;
pub mod units;

use crate::general::{GeneralKind, GeneralName};
use bevy::prelude::*;
pub use body::*;
pub use brain::*;
pub use physiology::*;
pub use units::*;

/// 分层构造同一个实体。Bevy 会将嵌套 Bundle 展开为可独立查询的组件。
#[derive(Bundle)]
pub struct Human {
    pub name: GeneralName,
    pub kind: GeneralKind,
    pub brain: Brain,
    pub body: Body,
    pub physiology: Physiology,
}

impl Human {
    pub fn new(name: GeneralName, kind: GeneralKind) -> Self {
        Self {
            name,
            kind,
            brain: Brain::default(),
            body: Body::default(),
            physiology: Physiology::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn body_bundles_expand_into_independent_components_on_one_entity() {
        let mut world = World::new();
        // 只统计实际生成的实体，排除分配器预留的索引。
        let initial_count = world.entity_count();
        let id = world.spawn(Body::default()).id();
        let entity = world.entity(id);
        assert_eq!(entity.archetype().iter_components().count(), 24);
        assert_eq!(world.entity_count(), initial_count + 1);
        assert!(entity.contains::<LeftEye>() && entity.contains::<RightEye>());
        assert!(entity.contains::<LeftEar>() && entity.contains::<RightEar>());
        assert!(entity.contains::<LeftLung>() && entity.contains::<RightLung>());
        assert!(entity.contains::<LeftKidney>() && entity.contains::<RightKidney>());
        assert!(entity.contains::<LeftHand>() && entity.contains::<RightHand>());
        assert!(entity.contains::<LeftFoot>() && entity.contains::<RightFoot>());
        world.entity_mut(id).remove::<LeftEye>();
        assert!(world.get::<LeftEye>(id).is_none());
        assert!(world.get::<RightEye>(id).is_some());
        assert!(world.get::<Face>(id).is_some());
        world.entity_mut(id).remove::<Torso>();
        assert!(world.get::<Heart>(id).is_none());
        assert!(world.get::<LeftLung>(id).is_none());
        assert!(world.get::<RightEye>(id).is_some());
    }

    #[test]
    fn eye_motion_does_not_dirty_organs_or_other_poses() {
        let mut world = World::new();
        let id = world.spawn(Body::default()).id();
        world.clear_trackers();
        world.get_mut::<LeftEyePose>(id).unwrap().rotation = Quat::from_rotation_x(0.1);
        let entity = world.entity(id);
        assert!(entity.get_ref::<LeftEyePose>().unwrap().is_changed());
        assert!(!entity.get_ref::<RightEyePose>().unwrap().is_changed());
        assert!(!entity.get_ref::<HeadPose>().unwrap().is_changed());
        assert!(!entity.get_ref::<LeftEye>().unwrap().is_changed());
        assert!(!entity.get_ref::<RightEye>().unwrap().is_changed());
        assert!(!entity.get_ref::<Heart>().unwrap().is_changed());
    }

    #[test]
    fn ears_preserve_independent_health_in_head_snapshots() {
        let mut human = Human::new(GeneralName("1".into()), GeneralKind(0));
        human.body.head.ears.left.condition = Percent::new(65.0);
        let encoded = serde_json::to_string(&human.body.head).unwrap();
        let head: Head = serde_json::from_str(&encoded).unwrap();
        assert_eq!(head.ears.left.condition.value(), 65.0);
        assert_eq!(head.ears.right.condition.value(), 100.0);
        assert_eq!(head.ears.left.minimum_frequency.value(), 20.0);
        assert_eq!(head.ears.right.maximum_frequency.value(), 20_000.0);
        assert_eq!(human.brain.perceptive.hearing, Hearing::default());
    }

    #[test]
    fn paired_parts_round_trip_independently() {
        let mut human = Human::new(GeneralName("1".into()), GeneralKind(0));
        human.body.head.eyes.left.acuity = Percent::new(70.0);
        human.body.torso.lungs.right.capacity = Milliliters::new(2450.0);
        human.body.torso.kidneys.left.filtration_rate = MillilitersPerMinute::new(42.0);
        human.body.hands.right.grip_strength = Newtons::new(230.0);
        human.body.feet.left.balance = Percent::new(80.0);

        let parts = (
            human.body.head,
            human.body.torso,
            human.body.hands,
            human.body.feet,
        );
        let encoded = serde_json::to_string(&parts).unwrap();
        let decoded: (Head, Torso, Hands, Feet) = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, parts);
        let (head, torso, hands, feet) = decoded;
        assert_eq!(head.eyes.right, RightEye::default());
        assert_eq!(torso.lungs.left, LeftLung::default());
        assert_eq!(torso.kidneys.right, RightKidney::default());
        assert_eq!(hands.left, LeftHand::default());
        assert_eq!(feet.right, RightFoot::default());
    }

    #[test]
    fn physiology_is_queryable_without_body_or_brain() {
        let mut world = World::new();
        let id = world.spawn(Physiology::default()).id();
        let mut entity = world.entity_mut(id);
        assert!(!entity.contains::<Heart>());
        assert!(!entity.contains::<Breathing>());
        assert_eq!(entity.get::<LifeState>(), Some(&LifeState::Alive));
        assert_eq!(entity.get::<Consciousness>(), Some(&Consciousness::Awake));
        assert_eq!(entity.get::<Fatigue>().unwrap().mental.value(), 0.0);
        assert_eq!(
            entity.get::<Metabolism>().unwrap().blood_glucose.value(),
            5.0
        );
        assert_eq!(entity.get::<Hydration>().unwrap().body_water.value(), 42.0);
        assert_eq!(
            entity
                .get::<Thermoregulation>()
                .unwrap()
                .core_temperature
                .value(),
            37.0
        );
        entity.insert(Consciousness::Unconscious);
        assert_eq!(entity.get::<LifeState>(), Some(&LifeState::Alive));

        let circulation = entity.get::<Circulation>().unwrap();
        let encoded = serde_json::to_string(circulation).unwrap();
        assert_eq!(
            serde_json::from_str::<Circulation>(&encoded).unwrap(),
            *circulation
        );
    }

    #[test]
    fn new_human_contains_the_complete_default_model() {
        let human = Human::new(GeneralName("7".into()), GeneralKind(3));

        assert_eq!(human.name, GeneralName("7".into()));
        assert_eq!(human.kind, GeneralKind(3));
        assert_eq!(
            human.brain.behavioral.breathing.respiratory_rate.value(),
            12.0
        );
        assert_eq!(human.brain.behavioral.breathing.tidal_volume.value(), 500.0);
        assert_eq!(human.body.torso.heart.rate.value(), 72.0);
        let lungs = &human.body.torso.lungs;
        assert_eq!(
            lungs.left.capacity.value() + lungs.right.capacity.value(),
            6000.0
        );
        let kidneys = &human.body.torso.kidneys;
        assert_eq!(
            kidneys.left.filtration_rate.value() + kidneys.right.filtration_rate.value(),
            125.0
        );
        assert_eq!(human.physiology.circulation.oxygen_saturation.value(), 98.0);
        assert_eq!(
            human.brain.perceptive.memory.capacity,
            Memory::DEFAULT_CAPACITY
        );
        assert_eq!(human.body.head.face.condition.value(), 100.0);
        assert_eq!(human.body.hands.left.dexterity.value(), 100.0);
        assert_eq!(human.body.feet.right.balance.value(), 100.0);
    }
}
