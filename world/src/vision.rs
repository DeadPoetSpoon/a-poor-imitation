//! 所有人物都在 WorldStep 中观察。几何和对象关联留在服务器。
mod geometry;
use crate::{population::PlayerCharacter, session::Session, simulation::Clock};
use base::{
    ObjectId, PersonPosition,
    connection::ClientKind,
    organism::*,
    protocol::LookInput,
    scene::{EYE_HEIGHT, EYE_SPACING, Sight, Wall, figure},
};
use bevy::prelude::*;
use bevy_replicon::prelude::*;
use geometry::{Lens, Target};
use std::collections::HashMap;

pub const REST_PITCH: f32 = -0.12;

#[derive(Component)]
pub struct LookIntent {
    source: Option<Entity>,
    free: bool,
    target: Vec2,
    torso: f32,
    head: Vec2,
    gaze: Vec2,
}
impl Default for LookIntent {
    fn default() -> Self {
        let initial = Vec2::new(0., REST_PITCH);
        Self {
            source: None,
            free: false,
            target: initial,
            torso: 0.,
            head: initial,
            gaze: initial,
        }
    }
}
impl LookIntent {
    pub fn cancel(&mut self) {
        // 断线或恢复只丢弃尚未执行的转角。眼睛已经看到的方向不能跳回滞后的躯干。
        self.target = if self.free {
            Vec2::new(self.torso, REST_PITCH)
        } else {
            self.gaze
        };
        self.free = false;
        self.source = None;
    }
    fn apply(&mut self, input: LookInput) {
        if self.free && !input.free {
            self.cancel();
        }
        self.free = input.free;
        let limit = if self.free {
            1.45
        } else {
            std::f32::consts::PI
        };
        self.target += input.delta.clamp_length_max(1.5);
        self.target.x = self.target.x.clamp(self.torso - limit, self.torso + limit);
        self.target.y = self.target.y.clamp(-1.4, 1.4);
    }
}

pub fn look(
    on: On<FromClient<LookInput>>,
    clock: Res<Clock>,
    sessions: Query<&Session>,
    mut people: Query<(&PlayerCharacter, &mut LookIntent)>,
) {
    let Some(client) = on.client_id.entity() else {
        return;
    };
    let Ok(session) = sessions.get(client) else {
        return;
    };
    let input = on.message;
    if session.kind != ClientKind::Observer
        || clock.paused
        || input.epoch != clock.epoch
        || !input.delta.is_finite()
        || input.delta.abs().max_element() > 1.51
    {
        return;
    }
    if let Some((_, mut intent)) = people.iter_mut().find(|(p, _)| p.player == session.player) {
        intent.apply(input);
        intent.source = Some(client);
    }
}

pub fn release(on: On<Remove, Session>, mut looks: Query<&mut LookIntent>) {
    for mut intent in &mut looks {
        if intent.source == Some(on.entity) {
            intent.cancel();
        }
    }
}

fn rotation(angles: Vec2) -> Quat {
    Quat::from_rotation_y(angles.x) * Quat::from_rotation_x(angles.y)
}

type Poses<'a> = (
    &'a mut BodyPose,
    &'a mut HeadPose,
    &'a mut LeftEyePose,
    &'a mut RightEyePose,
);
pub fn turn(clock: Res<Clock>, mut people: Query<(&mut LookIntent, Poses)>) {
    let dt = clock.dt();
    for (mut look, (mut body, mut head, mut left, mut right)) in &mut people {
        if look.gaze == look.target
            && look.head == look.target
            && (look.free || look.torso == look.target.x)
        {
            continue;
        }
        let l = &mut *look;
        // 快速眼动、头跟随、躯干追上。世界朝向转回各自的父坐标系。
        let approach = |v: Vec2, speed: f32| v + (l.target - v).clamp_length_max(speed * dt);
        l.gaze = approach(l.gaze, 12.);
        l.head = approach(l.head, 5.);
        if !l.free {
            l.torso += (l.target.x - l.torso).clamp(-3.2 * dt, 3.2 * dt);
        }
        l.head.x = l.head.x.clamp(l.torso - 1.45, l.torso + 1.45);
        l.gaze = l.head + (l.gaze - l.head).clamp_length_max(0.38);
        // 同时平移所有角度，跨越 ±π 时保持相对朝向连续。
        let shift = (l.torso / std::f32::consts::TAU).round() * std::f32::consts::TAU;
        l.torso -= shift;
        l.head.x -= shift;
        l.gaze.x -= shift;
        l.target.x -= shift;
        let body_q = Quat::from_rotation_y(l.torso);
        let head_q = rotation(l.head);
        let eye_q = head_q.inverse() * rotation(l.gaze);
        body.set_if_neq(BodyPose { rotation: body_q });
        head.set_if_neq(HeadPose {
            rotation: body_q.inverse() * head_q,
        });
        left.set_if_neq(LeftEyePose { rotation: eye_q });
        right.set_if_neq(RightEyePose { rotation: eye_q });
    }
}

/// 只关联连续可见的片段。重新出现时产生全新的观察编号。
#[derive(Component, Default)]
pub struct Tracking {
    eyes: Vec<Lens>,
    next: u64,
    active: HashMap<Entity, PerceptId>,
}

#[derive(bevy::ecs::query::QueryData)]
pub struct Anatomy {
    entity: Entity,
    id: &'static ObjectId,
    pos: &'static PersonPosition,
    body: &'static BodyPose,
    head: &'static HeadPose,
    hair: &'static Hair,
}

#[derive(bevy::ecs::query::QueryData)]
#[query_data(mutable)]
pub struct Witness {
    left: Option<&'static LeftEye>,
    right: Option<&'static RightEye>,
    left_pose: &'static LeftEyePose,
    right_pose: &'static RightEyePose,
    life: &'static LifeState,
    state: &'static Consciousness,
    vision: &'static mut Vision,
    tracking: &'static mut Tracking,
    sight: &'static mut Sight,
    recognition: &'static mut Recognition,
}

/// 空间未变时沿用上一步结果。比较完整场景也能发现移除墙体和人物。
#[derive(Default)]
pub struct Geometry {
    targets: Vec<Target>,
    walls: Vec<Wall>,
}

pub fn observe(
    mut cache: Local<Geometry>,
    bodies: Query<Anatomy>,
    walls: Query<&Wall>,
    mut witnesses: Query<(Anatomy, Witness)>,
) {
    let walls: Vec<_> = walls.iter().copied().collect();
    let targets: Vec<_> = bodies
        .iter()
        .map(|a| Target {
            entity: a.entity,
            id: *a.id,
            feet: a.pos.0,
            blocks: figure(a.pos.0, a.body.rotation, a.head.rotation, a.hair.color),
        })
        .collect();

    let unchanged = targets == cache.targets && walls == cache.walls;
    for (a, mut w) in &mut witnesses {
        let head = a.body.rotation * a.head.rotation;
        let origin = a.pos.0 + Vec3::Y * EYE_HEIGHT;
        let [left, right] = a.head.eye_rotations(a.body, w.left_pose, w.right_pose);
        let mut eyes = Vec::with_capacity(2);
        if *w.life != LifeState::Dead && *w.state == Consciousness::Awake {
            for (organ, q, side) in [
                (w.left.map(|e| &e.0), left, -1.),
                (w.right.map(|e| &e.0), right, 1.),
            ] {
                if let Some(eye) = organ
                    && eye.condition.value() > 0.
                    && eye.acuity.value() > 0.
                    && eye.field_of_view.value() > 0.
                {
                    eyes.push(Lens::new(
                        origin + head * Vec3::X * side * EYE_SPACING * 0.5,
                        q,
                        eye,
                        side,
                    ));
                }
            }
        }
        // 优先尝试视力好的一眼。较弱一眼仍可以补充墙角及周边的可见区域。
        eyes.sort_by(|a, b| b.quality.total_cmp(&a.quality));
        if unchanged && eyes == w.tracking.eyes && !w.tracking.is_added() {
            continue;
        }
        let mut sight = Sight {
            awake: !eyes.is_empty(),
            gaze: match eyes.as_slice() {
                [one] => one.rotation,
                _ => left.slerp(right, 0.5),
            },
            surfaces: Vec::new(),
        };
        let mut visible = Vec::new();
        let mut active = HashMap::new();
        let mut observed = std::collections::BTreeMap::new();
        if sight.awake {
            for target in &targets {
                if target.entity == a.entity {
                    continue;
                }
                let Some((patches, percept)) =
                    geometry::sample(a.entity, origin, &eyes, target, &targets, &walls)
                else {
                    continue;
                };
                let local = match w.tracking.active.get(&target.entity) {
                    Some(&id) => id,
                    None => {
                        w.tracking.next += 1;
                        PerceptId::Observed(w.tracking.next)
                    }
                };
                active.insert(target.entity, local);
                observed.insert(local, percept);
                visible.push(target.id);
                sight.surfaces.push(patches);
            }
        }
        // 不用服务器实体的遍历顺序作为客户端追踪标识。
        sight.surfaces.sort_by_key(|patches| patches[0].center);
        let focus = w.vision.focused_target.filter(|id| visible.contains(id));
        w.vision.set_if_neq(Vision {
            visible_targets: visible,
            focused_target: focus,
            perceived_brightness: Percent::new(if sight.awake { 80. } else { 0. }),
        });
        w.sight.set_if_neq(sight);
        w.tracking.active = active;
        w.tracking.eyes = eyes;
        for (id, percept) in &w.recognition.0 {
            if matches!(id, PerceptId::Imagined(_)) {
                observed.insert(*id, percept.clone());
            }
        }
        if w.recognition.0 != observed {
            w.recognition.0 = observed;
        }
    }
    cache.targets = targets;
    cache.walls = walls;
}

#[cfg(test)]
mod tests {
    use super::*;
    use base::general::{GeneralKind, GeneralName};
    use base::scene::Patch;

    fn actor(world: &mut World, id: u64, feet: Vec3) -> Entity {
        world
            .spawn((
                Human::new(GeneralName(format!("Hidden-{id}")), GeneralKind::HUMAN),
                ObjectId(id),
                PersonPosition(feet),
                Tracking::default(),
                Sight::default(),
            ))
            .id()
    }

    fn scene() -> (App, Entity, Entity) {
        let mut app = App::new();
        app.add_systems(Update, observe);
        let a = actor(app.world_mut(), 1, Vec3::ZERO);
        let b = actor(app.world_mut(), 2, Vec3::NEG_Z * 400.);
        (app, a, b)
    }
    fn sees(app: &mut App, entity: Entity) -> bool {
        app.update();
        !app.world()
            .get::<Sight>(entity)
            .unwrap()
            .surfaces
            .is_empty()
    }

    #[test]
    fn vision_is_directional_and_uses_height_distance_and_the_nearest_occluder() {
        let (mut app, a, b) = scene();
        assert!(sees(&mut app, a));
        assert!(!sees(&mut app, b));
        let local = *app
            .world()
            .get::<Recognition>(a)
            .unwrap()
            .0
            .keys()
            .next()
            .unwrap();
        let wall = app
            .world_mut()
            .spawn(Wall {
                center: Vec3::new(0., 100., -600.),
                half: Vec3::new(100., 100., 5.),
            })
            .id();
        assert!(sees(&mut app, a));
        app.world_mut().get_mut::<Wall>(wall).unwrap().center.z = -200.;
        assert!(!sees(&mut app, a));
        assert!(app.world().get::<Recognition>(a).unwrap().0.is_empty());
        app.world_mut().get_mut::<PersonPosition>(b).unwrap().y = 650.;
        assert!(!sees(&mut app, a));
        app.world_mut().get_mut::<HeadPose>(a).unwrap().rotation = Quat::from_rotation_x(0.7);
        assert!(sees(&mut app, a));
        assert!(
            !app.world()
                .get::<Recognition>(a)
                .unwrap()
                .0
                .contains_key(&local)
        );
        assert!(
            app.world()
                .get::<Sight>(a)
                .unwrap()
                .offsets()
                .all(|d| d.y > 450.)
        );
        app.world_mut().get_mut::<PersonPosition>(b).unwrap().z = -3000.;
        assert!(!sees(&mut app, a));
        app.world_mut().get_mut::<HeadPose>(a).unwrap().rotation = Quat::IDENTITY;
        app.world_mut().despawn(wall);
        app.world_mut().get_mut::<PersonPosition>(b).unwrap().0 = Vec3::NEG_Z * 400.;
        let front = actor(app.world_mut(), 3, Vec3::NEG_Z * 200.);
        assert!(sees(&mut app, a));
        // 2 米处头部两侧的缝隙仍露出后方人物的肩头，不能直接剔除整个人。
        let behind: Vec<_> = app
            .world()
            .get::<Sight>(a)
            .unwrap()
            .surfaces
            .iter()
            .flatten()
            .map(|patch| Patch::cm(patch.center))
            .filter(|p| p.z < -300.)
            .collect();
        assert!(!behind.is_empty() && behind.iter().all(|p| p.x.abs() > 20. && p.y > -35.));
        app.world_mut().get_mut::<PersonPosition>(front).unwrap().z = -40.;
        assert!(sees(&mut app, a));
        assert_eq!(
            app.world().get::<Vision>(a).unwrap().visible_targets,
            [ObjectId(3)]
        );
    }

    #[test]
    fn one_eye_can_see_a_sliver_without_learning_a_name_or_body_center() {
        let (mut app, a, _) = scene();
        let wall = app
            .world_mut()
            .spawn(Wall {
                center: Vec3::new(-85., 100., -200.),
                half: Vec3::new(100., 100., 0.1),
            })
            .id();
        assert!(sees(&mut app, a));
        let sight = app.world().get::<Sight>(a).unwrap();
        assert!(
            sight.surfaces[0]
                .iter()
                .all(|patch| Patch::cm(patch.center).x > 24.)
        );
        let observations = app.world().get::<Recognition>(a).unwrap();
        assert!(observations.0.values().all(|p| {
            !p.description.contains("Hidden")
                && !p
                    .cues
                    .contains_key(&Cue::Pattern(Pattern::UprightHumanOutline))
        }));
        app.world_mut().get_mut::<RightEye>(a).unwrap().condition = Percent::new(0.);
        assert!(!sees(&mut app, a));
        app.world_mut().despawn(wall);
        assert!(sees(&mut app, a));
        app.world_mut().get_mut::<LeftEye>(a).unwrap().acuity = Percent::new(0.);
        assert!(!sees(&mut app, a));
        app.world_mut().get_mut::<RightEye>(a).unwrap().condition = Percent::new(100.);
        for state in [
            Consciousness::Sleeping,
            Consciousness::Unconscious,
            Consciousness::Awake,
        ] {
            app.world_mut().entity_mut(a).insert(state);
            assert_eq!(sees(&mut app, a), state == Consciousness::Awake);
        }
        app.world_mut().entity_mut(a).insert(LifeState::Dead);
        assert!(!sees(&mut app, a));
    }

    #[test]
    fn glance_returns_to_body_and_normal_turn_leads_with_the_eyes() {
        let mut app = App::new();
        app.insert_resource(Clock::new(64, 1., false))
            .add_systems(Update, turn);
        let a = actor(app.world_mut(), 1, Vec3::ZERO);
        let mut look = LookIntent::default();
        look.apply(LookInput {
            delta: Vec2::X,
            free: true,
            epoch: 0,
        });
        app.world_mut().entity_mut(a).insert(look);
        app.update();
        let l = app.world().get::<LookIntent>(a).unwrap();
        assert!(l.gaze.x > l.head.x && l.head.x > l.torso);
        for _ in 0..40 {
            app.update();
        }
        assert_eq!(
            app.world().get::<BodyPose>(a).unwrap().rotation,
            Quat::IDENTITY
        );
        app.world_mut()
            .get_mut::<LookIntent>(a)
            .unwrap()
            .apply(LookInput {
                delta: Vec2::ZERO,
                free: false,
                epoch: 0,
            });
        for _ in 0..40 {
            app.update();
        }
        assert_eq!(app.world().get::<LookIntent>(a).unwrap().gaze.x, 0.);
        app.world_mut()
            .get_mut::<LookIntent>(a)
            .unwrap()
            .apply(LookInput {
                delta: Vec2::X,
                free: false,
                epoch: 0,
            });
        for _ in 0..40 {
            app.update();
        }
        assert!(
            app.world()
                .get::<BodyPose>(a)
                .unwrap()
                .rotation
                .abs_diff_eq(Quat::from_rotation_y(1.), 1e-5)
        );
    }
}
