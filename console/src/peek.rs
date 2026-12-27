//! 只读取当前同步快照。单项格式由 base 的 Display 提供。
use std::{any::TypeId, fmt::Display};

use base::{
    HumanStatus, ObjectId, PersonPosition,
    general::{GeneralKind, GeneralName},
    organism::*,
};
use bevy::{ecs::reflect::ReflectComponent, prelude::*};
use bevy_replicon::shared::replication::rules::ReplicationRules;

use crate::command::PeekMode;

fn row(label: &str, value: Option<impl Display>) -> String {
    match value {
        Some(value) => format!("  {label:<12} {value}"),
        None => format!("  {label:<12} --"),
    }
}

pub(crate) fn peek(
    world: &mut World,
    name: impl ToString,
    mode: PeekMode,
) -> Result<String, String> {
    let name = name.to_string();
    let mut humans: Vec<_> = world
        .query::<(Entity, &GeneralName, &ObjectId, Option<&GeneralKind>)>()
        .iter(world)
        .filter(|(_, general_name, _, kind)| {
            general_name.0 == name && kind.is_none_or(|k| *k == GeneralKind::HUMAN)
        })
        .map(|(entity, _, id, _)| (*id, entity))
        .collect();
    humans.sort_by_key(|(id, entity)| (id.0, *entity));
    if humans.is_empty() {
        return Err(format!("No Human with GeneralName {name}."));
    }

    let mut lines = Vec::new();
    for (id, entity) in humans {
        let human = world.entity(entity);
        let status = human.get::<HumanStatus>();
        let owner = status.map(|s| {
            s.owner
                .map_or_else(|| "Unassigned".into(), |id| id.to_string())
        });
        let breathing = human.get::<Breathing>();
        let circulation = human.get::<Circulation>();
        let life_state = human.get::<LifeState>();
        let consciousness = human.get::<Consciousness>();
        let heart = human.get::<Heart>();
        let memory = human.get::<Memory>();

        if !lines.is_empty() {
            lines.push(String::new());
        }
        lines.extend([
            id.to_string(),
            row("Name", human.get::<GeneralName>()),
            row("Kind", human.get::<GeneralKind>()),
            row("Position", human.get::<PersonPosition>()),
            row("Status", status),
            row("Owner", owner),
            String::new(),
        ]);
        if mode == PeekMode::Summary {
            lines.extend([
                row("Life", life_state),
                row("Awareness", consciousness),
                row("Breathing", breathing),
                row("Heart rate", heart.map(|h| h.rate)),
                row("Blood O₂", circulation.map(|c| c.oxygen_saturation)),
                row("Memory", memory),
            ]);
            continue;
        }

        let hearing = human.get::<Hearing>();
        lines.extend([
            "[Physiology]".into(),
            row("Life", life_state),
            row("Awareness", consciousness),
            row("Circulation", circulation),
            row("Metabolism", human.get::<Metabolism>()),
            row("Hydration", human.get::<Hydration>()),
            row("Temperature", human.get::<Thermoregulation>()),
            row("Fatigue", human.get::<Fatigue>()),
            String::new(),
            "[Behavioral Brain]".into(),
            row("Autonomic", human.get::<AutonomicRegulation>()),
            row("Breathing", breathing),
            row("Locomotion", human.get::<Locomotion>()),
            String::new(),
            "[Perceptive Brain]".into(),
            row("Vision", human.get::<Vision>()),
            row("Hearing", hearing),
        ]);
        if let Some(hearing) = hearing {
            for (index, sound) in hearing.perceived_sounds.iter().enumerate() {
                lines.push(row(&format!("  #{}", index + 1), Some(sound)));
            }
        }
        lines.push(row("Body senses", human.get::<Interoception>()));
        lines.push(row("Memory", memory));
        if let Some(memory) = memory {
            for (index, entry) in memory.entries.iter().enumerate() {
                lines.push(row(&format!("  #{}", index + 1), Some(entry)));
            }
        }

        lines.extend([
            String::new(),
            "[Head]".into(),
            row("Face", human.get::<Face>()),
            row("Left eye", human.get::<LeftEye>()),
            row("Right eye", human.get::<RightEye>()),
            row("Left ear", human.get::<LeftEar>()),
            row("Right ear", human.get::<RightEar>()),
            row("Nose", human.get::<Nose>()),
            row("Mouth", human.get::<Mouth>()),
            row("Hair", human.get::<Hair>()),
            String::new(),
            "[Torso]".into(),
            row("Heart", human.get::<Heart>()),
            row("Left lung", human.get::<LeftLung>()),
            row("Right lung", human.get::<RightLung>()),
            row("Stomach", human.get::<Stomach>()),
            row("Liver", human.get::<Liver>()),
            row("Left kidney", human.get::<LeftKidney>()),
            row("Right kidney", human.get::<RightKidney>()),
            row("Intestines", human.get::<Intestines>()),
            String::new(),
            "[Hands]".into(),
            row("Left", human.get::<LeftHand>()),
            row("Right", human.get::<RightHand>()),
            String::new(),
            "[Feet]".into(),
            row("Left", human.get::<LeftFoot>()),
            row("Right", human.get::<RightFoot>()),
        ]);
        lines.extend([
            String::new(),
            "[Pose · quaternion xyzw]".into(),
            row("Body", human.get::<BodyPose>().map(|p| p.rotation)),
            row("Head", human.get::<HeadPose>().map(|p| p.rotation)),
            row("Left eye", human.get::<LeftEyePose>().map(|p| p.rotation)),
            row("Right eye", human.get::<RightEyePose>().map(|p| p.rotation)),
        ]);
        append_other(world, human, &mut lines);
    }
    Ok(lines.join("\n"))
}

// 仅对尚无专用展示的复制组件使用反射，跳过私有组件及客户端内部状态。
fn append_other(world: &World, human: EntityRef<'_>, lines: &mut Vec<String>) {
    let displayed = [
        TypeId::of::<ObjectId>(),
        TypeId::of::<GeneralName>(),
        TypeId::of::<GeneralKind>(),
        TypeId::of::<PersonPosition>(),
        TypeId::of::<HumanStatus>(),
        TypeId::of::<Breathing>(),
        TypeId::of::<Locomotion>(),
        TypeId::of::<Hearing>(),
        TypeId::of::<Memory>(),
        TypeId::of::<AutonomicRegulation>(),
        TypeId::of::<Vision>(),
        TypeId::of::<Interoception>(),
        TypeId::of::<Circulation>(),
        TypeId::of::<Metabolism>(),
        TypeId::of::<Hydration>(),
        TypeId::of::<Thermoregulation>(),
        TypeId::of::<Fatigue>(),
        TypeId::of::<LifeState>(),
        TypeId::of::<Consciousness>(),
        TypeId::of::<Face>(),
        TypeId::of::<LeftEye>(),
        TypeId::of::<RightEye>(),
        TypeId::of::<LeftEar>(),
        TypeId::of::<RightEar>(),
        TypeId::of::<Nose>(),
        TypeId::of::<Mouth>(),
        TypeId::of::<Hair>(),
        TypeId::of::<Heart>(),
        TypeId::of::<LeftLung>(),
        TypeId::of::<RightLung>(),
        TypeId::of::<Stomach>(),
        TypeId::of::<Liver>(),
        TypeId::of::<LeftKidney>(),
        TypeId::of::<RightKidney>(),
        TypeId::of::<Intestines>(),
        TypeId::of::<LeftHand>(),
        TypeId::of::<RightHand>(),
        TypeId::of::<LeftFoot>(),
        TypeId::of::<RightFoot>(),
        TypeId::of::<BodyPose>(),
        TypeId::of::<HeadPose>(),
        TypeId::of::<LeftEyePose>(),
        TypeId::of::<RightEyePose>(),
    ];
    let registry = world.resource::<AppTypeRegistry>().read();
    let rules = world.resource::<ReplicationRules>();
    let mut other = Vec::new();
    for id in human.archetype().iter_components() {
        let Some(info) = world.components().get_info(id) else {
            continue;
        };
        if info.type_id().is_some_and(|ty| displayed.contains(&ty))
            || !rules
                .iter()
                .any(|rule| rule.components.iter().any(|component| component.id == id))
        {
            continue;
        }
        let full_name = info.name().to_string();
        let name = full_name.rsplit("::").next().unwrap_or(&full_name);
        let value = info
            .type_id()
            .and_then(|ty| registry.get(ty))
            .and_then(|registration| registration.data::<ReflectComponent>())
            .and_then(|component| component.reflect(human))
            .map_or_else(
                || "<cannot expand: reflection is not registered>".into(),
                |value| format!("{value:?}"),
            );
        other.push(row(name, Some(value)));
    }
    if !other.is_empty() {
        other.sort();
        lines.push(String::new());
        lines.push("[Other]".into());
        lines.extend(other);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base::{
        BasePlugin, Human, WorldOverview,
        organism::{MemoryContent, MemoryEntry, MemoryTag, MetersPerSecond, Percent, Timestamp},
    };
    use bevy::state::app::StatesPlugin;
    use bevy_replicon::prelude::RepliconPlugins;

    fn app_with_human() -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins((StatesPlugin, RepliconPlugins, BasePlugin));
        let entity = app
            .world_mut()
            .spawn((
                Human::new(GeneralName("1".into()), GeneralKind(0)),
                ObjectId(1),
                PersonPosition(Vec3::new(-120.0, 0.0, 30.0)),
                HumanStatus::default(),
            ))
            .id();
        (app, entity)
    }

    #[test]
    fn summary_and_full_group_the_default_snapshot() {
        let (mut app, _) = app_with_human();
        let world = app.world_mut();
        let header = "Object #1
  Name         1
  Kind         0
  Position     (-120.00, 0.00, 30.00)
  Status       Idle
  Owner        Unassigned";
        assert_eq!(
            peek(world, 1, PeekMode::Summary).unwrap(),
            format!(
                "{header}

  Life         Alive
  Awareness    Awake
  Breathing    12 breaths/min · 500 mL · Inhaling
  Heart rate   72 bpm
  Blood O₂     98%
  Memory       0 / 32"
            )
        );

        let full = peek(world, 1, PeekMode::Full).unwrap();
        assert_eq!(
            full,
            format!(
                "{header}

[Physiology]
  Life         Alive
  Awareness    Awake
  Circulation  Volume 5000 mL · BP 120/80 mmHg · Blood O₂ 98%
  Metabolism   Reserve 100% · Power 80 W · Glucose 5 mmol/L
  Hydration    Water 42 L · Sodium 140 mmol/L
  Temperature  Core 37 °C · Target 37 °C
  Fatigue      Physical 0% · Mental 0%

[Behavioral Brain]
  Autonomic    Cardiac drive 0% · Respiratory drive 0%
  Breathing    12 breaths/min · 500 mL · Inhaling
  Locomotion   Direction (0.00, 0.00) · Speed 0 m/s

[Perceptive Brain]
  Vision       Visible none · Focus none · Brightness 0%
  Hearing      0 sounds
  Body senses  Hunger 0% · Thirst 0% · Breathlessness 0% · Pain 0% · Cold 0% · Heat 0% · Sleepiness 0%
  Memory       0 / 32

[Head]
  Face         Health 100% · Neutral
  Left eye     Health 100% · Acuity 100% · FOV 160°
  Right eye    Health 100% · Acuity 100% · FOV 160°
  Left ear     Health 100% · Sensitivity 100% · 20–20000 Hz
  Right ear    Health 100% · Sensitivity 100% · 20–20000 Hz
  Nose         Health 100% · Sensitivity 100%
  Mouth        Health 100% · Jaw force 400 N
  Hair         Health 100% · Black · 50 mm

[Torso]
  Heart        Health 100% · 72 bpm · Stroke volume 70 mL
  Left lung    Health 100% · Capacity 3000 mL · Gas exchange 100%
  Right lung   Health 100% · Capacity 3000 mL · Gas exchange 100%
  Stomach      Health 100% · 0 / 1500 mL
  Liver        Health 100% · Function 100%
  Left kidney  Health 100% · Filtration 62.5 mL/min
  Right kidney Health 100% · Filtration 62.5 mL/min
  Intestines   Health 100% · Length 5 m · Fullness 0%

[Hands]
  Left         Health 100% · Grip 400 N · Dexterity 100%
  Right        Health 100% · Grip 400 N · Dexterity 100%

[Feet]
  Left         Health 100% · Length 0.26 m · Balance 100%
  Right        Health 100% · Length 0.26 m · Balance 100%

[Pose · quaternion xyzw]
  Body         [0, 0, 0, 1]
  Head         [0, 0, 0, 1]
  Left eye     [0, 0, 0, 1]
  Right eye    [0, 0, 0, 1]"
            )
        );
    }

    #[test]
    fn physiology_and_perception_are_independent_snapshots() {
        use base::organism::{BreathingPhase, Decision, PerceivedSound};
        let (mut app, entity) = app_with_human();
        let world = app.world_mut();
        let mut human = world.entity_mut(entity);
        human.insert(Consciousness::Sleeping);
        human.get_mut::<Circulation>().unwrap().oxygen_saturation = Percent::new(93.0);
        human.get_mut::<Interoception>().unwrap().hunger = Percent::new(12.0);
        human.get_mut::<Decision>().unwrap().hold_breath = true;
        human.get_mut::<Breathing>().unwrap().phase = BreathingPhase::Exhaling;
        human
            .get_mut::<Hearing>()
            .unwrap()
            .perceived_sounds
            .push(PerceivedSound {
                source: Some(ObjectId(3)),
                loudness: Percent::new(25.0),
                focused: true,
            });
        human
            .get_mut::<Vision>()
            .unwrap()
            .visible_targets
            .push(ObjectId(2));
        human.remove::<Torso>();

        let summary = peek(world, 1, PeekMode::Summary).unwrap();
        assert!(summary.contains("Life         Alive\n  Awareness    Sleeping"));
        assert!(summary.contains("Heart rate   --\n  Blood O₂     93%"));
        let full = peek(world, 1, PeekMode::Full).unwrap();
        for value in [
            "Blood O₂ 93%",
            "Reserve 100%",
            "Hunger 12%",
            "500 mL · Exhaling",
            "Visible Object #2 · Focus none",
            "1 sound\n    #1         Object #3 · Loudness 25% · Focused",
        ] {
            assert!(full.contains(value), "{value} missing from {full}");
        }
        assert!(!full.contains("Decision"));
        assert!(!full.contains("[Other]"));
    }

    #[test]
    fn status_is_independent_of_locomotion_and_only_full_lists_memories() {
        let (mut app, entity) = app_with_human();
        let world = app.world_mut();
        let mut memory = Memory::default();
        for (target, tag, strength, time) in [
            (2, MemoryTag::Sound, 85.0, 120),
            (3, MemoryTag::Location, 60.0, 135),
        ] {
            memory.remember(MemoryEntry {
                content: MemoryContent::Object {
                    target: ObjectId(target),
                    tag,
                },
                strength: Percent::new(strength),
                timestamp: Timestamp(time),
            });
        }
        world.entity_mut(entity).insert((
            memory,
            HumanStatus {
                moving: true,
                owner: Some(42),
            },
        ));
        let summary = peek(world, 1, PeekMode::Summary).unwrap();
        assert!(summary.contains("Status       Moving\n  Owner        42"));
        assert!(summary.ends_with("Memory       2 / 32"));
        assert!(!summary.contains("Strength"));
        let full = peek(world, 1, PeekMode::Full).unwrap();
        assert!(full.contains("Status       Moving"));
        assert!(full.contains("Direction (0.00, 0.00) · Speed 0 m/s"));
        assert!(full.contains(
            "  Memory       2 / 32
    #1         Object #2 · Sound · Strength 85% · Time 120
    #2         Object #3 · Location · Strength 60% · Time 135"
        ));
        world.entity_mut(entity).insert(Locomotion {
            direction: Vec2::new(-0.5, 0.75),
            speed: MetersPerSecond::new(1.5),
        });
        assert!(
            peek(world, 1, PeekMode::Full)
                .unwrap()
                .contains("Direction (-0.50, 0.75) · Speed 1.5 m/s")
        );
    }

    #[test]
    fn sorts_matches_and_marks_missing_data_without_inventing_defaults() {
        let (mut app, _) = app_with_human();
        let world = app.world_mut();
        world.spawn((GeneralName("1".into()), ObjectId(0)));
        world.spawn((GeneralName("2".into()), ObjectId(9)));
        world.spawn((GeneralName("1".into()), ObjectId(42), GeneralKind(1)));
        for mode in [PeekMode::Summary, PeekMode::Full] {
            let result = peek(world, 1, mode).unwrap();
            assert!(result.starts_with("Object #0\n  Name         1\n  Kind         --"));
            assert!(result.contains("Status       --\n  Owner        --"));
            assert!(result.contains("Memory       --"));
            assert!(result.contains("\n\nObject #1\n"));
            assert!(!result.contains("Object #42"));
            assert!(!result.contains("Object #9"));
            assert_eq!(
                peek(world, 99, mode).unwrap_err(),
                "No Human with GeneralName 99."
            );
        }
    }

    #[test]
    fn missing_organ_does_not_hide_its_neighbors() {
        let (mut app, entity) = app_with_human();
        let world = app.world_mut();
        world.entity_mut(entity).remove::<(LeftEye, Heart)>();
        let full = peek(world, 1, PeekMode::Full).unwrap();
        assert!(full.contains("Left eye     --\n  Right eye    Health 100%"));
        assert!(full.contains("Heart        --\n  Left lung    Health 100%"));
        assert!(
            peek(world, 1, PeekMode::Summary)
                .unwrap()
                .contains("Heart rate   --")
        );
        assert!(!full.contains("[Other]"));
    }

    #[test]
    fn full_distinguishes_left_and_right_health() {
        let (mut app, entity) = app_with_human();
        let world = app.world_mut();
        let mut human = world.entity_mut(entity);
        human.get_mut::<RightEye>().unwrap().condition = Percent::new(81.0);
        human.get_mut::<LeftEar>().unwrap().condition = Percent::new(82.0);
        human.get_mut::<LeftLung>().unwrap().condition = Percent::new(83.0);
        human.get_mut::<RightKidney>().unwrap().condition = Percent::new(84.0);
        human.get_mut::<LeftHand>().unwrap().condition = Percent::new(85.0);
        human.get_mut::<RightFoot>().unwrap().condition = Percent::new(86.0);
        let full = peek(world, 1, PeekMode::Full).unwrap();
        for (side, health) in [
            ("Right eye", 81),
            ("Left ear", 82),
            ("Left lung", 83),
            ("Right kidney", 84),
            ("Left", 85),
            ("Right", 86),
        ] {
            assert!(full.contains(&format!("  {side:<12} Health {health}%")));
        }
        assert_eq!(full.matches("Blood O₂").count(), 1);
    }

    #[test]
    fn other_includes_only_unhandled_replicated_components() {
        #[derive(Component, Reflect)]
        #[reflect(Component)]
        struct Owner;
        #[derive(Component, Reflect)]
        #[reflect(Component)]
        struct MoveIntent;

        let (mut app, entity) = app_with_human();
        app.register_type::<Owner>().register_type::<MoveIntent>();
        let world = app.world_mut();
        // WorldOverview is normally on its own entity. Reuse its replication rule here.
        world.entity_mut(entity).insert((
            Owner,
            MoveIntent,
            WorldOverview {
                total_connections: 37,
                ..default()
            },
        ));
        assert!(
            !peek(world, 1, PeekMode::Summary)
                .unwrap()
                .contains("[Other]")
        );
        let full = peek(world, 1, PeekMode::Full).unwrap();
        let other = full.split_once("[Other]\n").unwrap().1;
        assert!(other.contains("WorldOverview"));
        assert!(other.contains("37"));
        assert_eq!(other.lines().count(), 1);
        for hidden in ["Decision", "MoveIntent", "Owner", "HumanStatus", "Memory"] {
            assert!(!other.contains(hidden), "{other}");
        }
    }
}
