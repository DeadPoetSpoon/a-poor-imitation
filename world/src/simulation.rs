//! 网络仍使用 Bevy 默认的真实时间调度。游戏系统只在 WorldStep 内运行。
use crate::vision;
use crate::{
    config::Config,
    permissions,
    population::PlayerCharacter,
    session::{Session, notify},
};
use base::{
    HumanStatus, MoveDirection, PersonPosition, connection::ClientKind, organism::BodyPose,
    protocol::*, scene::Wall,
};
use bevy::{ecs::schedule::ScheduleLabel, prelude::*};
use bevy_replicon::prelude::*;
use std::time::{Duration, Instant};

#[derive(Component, Default)]
pub struct MoveIntent {
    source: Option<Entity>,
    direction: Vec2,
}
#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
struct WorldStep;

pub struct SimulationPlugin;
impl Plugin for SimulationPlugin {
    fn build(&self, app: &mut App) {
        let config = &app.world().resource::<Config>().time;
        let clock = Clock::new(config.tick_rate, config.speed, config.paused);
        app.insert_resource(clock)
            .init_schedule(WorldStep)
            .add_systems(
                WorldStep,
                (
                    vision::turn,
                    integrate,
                    vision::observe,
                    crate::cognition::fade.run_if(hour_boundary),
                    crate::cognition::learn,
                    crate::cognition::reason,
                    crate::cognition::recall,
                )
                    .chain(),
            )
            .add_systems(Update, advance)
            .add_observer(control)
            .add_observer(buffer)
            .add_observer(vision::look)
            .add_observer(vision::release)
            .add_observer(release);
    }
}

#[derive(Resource)]
pub struct Clock {
    pub paused: bool,
    pub speed: f64,
    pub actual: f64,
    pub epoch: u64,
    ticks: u64,
    rate: f64,
    fractional: f64,
    sample_seconds: f64,
    sample_ticks: u64,
}
impl Clock {
    pub(crate) fn new(rate: u32, speed: f64, paused: bool) -> Self {
        Self {
            paused,
            speed,
            rate: rate.into(),
            actual: 0.,
            epoch: 0,
            ticks: 0,
            fractional: 0.,
            sample_seconds: 0.,
            sample_ticks: 0,
        }
    }
    pub fn dt(&self) -> f32 {
        self.rate.recip() as f32
    }
    pub fn elapsed(&self) -> f64 {
        self.ticks as f64 / self.rate
    }
    /// advance 在 WorldStep 完成后才累加 ticks。
    pub fn step_end(&self) -> base::organism::Timestamp {
        base::organism::Timestamp(self.ticks + 1)
    }
    pub fn hour_ticks(&self) -> u64 {
        self.rate as u64 * 3600
    }

    fn due(&mut self, seconds: f64) -> u64 {
        if self.paused || seconds <= 0. {
            return 0;
        }
        let total = self.fractional + seconds * self.speed * self.rate;
        self.fractional = if total.is_finite() { total.fract() } else { 0. };
        // u64 饱和转换。每轮另有现实时间预算，未执行的整数步不积压。
        total as u64
    }
    fn record(&mut self, real: f64, steps: u64) {
        self.sample_seconds += real;
        self.sample_ticks += steps;
        if self.sample_seconds >= 0.5 {
            self.actual = self.sample_ticks as f64 / self.rate / self.sample_seconds;
            self.sample_seconds = 0.;
            self.sample_ticks = 0;
        }
    }
}

fn hour_boundary(clock: Res<Clock>) -> bool {
    clock.step_end().0.is_multiple_of(clock.hour_ticks())
}

fn control(
    on: On<FromClient<Control>>,
    sessions: Query<&Session>,
    mut clock: ResMut<Clock>,
    mut intents: Query<&mut MoveIntent>,
    mut looks: Query<&mut vision::LookIntent>,
    mut commands: Commands,
) {
    let Some(client) = on.client_id.entity() else {
        return;
    };
    let Ok(session) = sessions.get(client) else {
        return;
    };
    if !permissions::permits(session.kind, &on.message) {
        return;
    }
    let msg = match on.message {
        Control::Pause => {
            clock.paused = true;
            clock.actual = 0.;
            clock.sample_seconds = 0.;
            clock.sample_ticks = 0;
            "Paused".to_string()
        }
        Control::Resume => {
            if clock.paused {
                clock.paused = false;
                clock.epoch += 1;
                for mut look in &mut looks {
                    look.cancel();
                }
                for mut intent in &mut intents {
                    *intent = MoveIntent::default();
                }
            }
            "Running".into()
        }
        Control::Speed(value) if value.is_finite() && value > 0. => {
            clock.speed = value;
            format!("Speed {value}x")
        }
        Control::Speed(_) => "Speed must be finite and positive".into(),
        _ => return,
    };
    notify(&mut commands, on.client_id, Notice::Message(msg));
}

fn buffer(
    on: On<FromClient<MoveDirection>>,
    clock: Res<Clock>,
    sessions: Query<&Session>,
    mut people: Query<(&PlayerCharacter, &mut MoveIntent)>,
) {
    let Some(client) = on.client_id.entity() else {
        return;
    };
    let Ok(session) = sessions.get(client) else {
        return;
    };
    let input = &on.message;
    if session.kind != ClientKind::Observer
        || clock.paused
        || input.epoch != clock.epoch
        || !input.direction.is_finite()
    {
        return;
    }
    if let Some((_, mut intent)) = people.iter_mut().find(|(p, _)| p.player == session.player) {
        intent.source = Some(client);
        intent.direction = input.direction.normalize_or_zero();
    }
}
fn release(on: On<Remove, Session>, mut intents: Query<&mut MoveIntent>) {
    for mut intent in &mut intents {
        if intent.source == Some(on.entity) {
            *intent = default();
        }
    }
}

pub fn advance(world: &mut World) {
    if world.resource::<Clock>().paused {
        return;
    }
    let real = world.resource::<Time<Real>>().delta_secs_f64();
    let due = world.resource_mut::<Clock>().due(real);
    let start = Instant::now();
    let mut steps = 0;
    while steps < due {
        world.run_schedule(WorldStep);
        world.resource_mut::<Clock>().ticks += 1;
        steps += 1;
        if start.elapsed() >= Duration::from_millis(4) {
            break;
        }
    }
    world.resource_mut::<Clock>().record(real, steps);
}
fn integrate(
    clock: Res<Clock>,
    walls: Query<&Wall>,
    mut people: Query<(
        &mut PersonPosition,
        &BodyPose,
        &MoveIntent,
        &mut HumanStatus,
    )>,
) {
    let distance = 300. * clock.dt();
    for (mut pos, body, intent, mut status) in &mut people {
        let step =
            body.rotation * Vec3::new(intent.direction.x, 0., -intent.direction.y) * distance;
        let mut next = pos.0;
        // 分轴扫过有限墙体，允许沿墙滑动。保留脚底高度。
        for (axis, other) in [(0, 2), (2, 0)] {
            let mut travel = step[axis];
            for wall in &walls {
                let d = next - wall.center;
                if d.y >= wall.half.y
                    || d.y + 178. <= -wall.half.y
                    || d[other].abs() >= wall.half[other] + 24.
                {
                    continue;
                }
                let edge = wall.half[axis] + 24.;
                if d[axis] <= -edge {
                    travel = travel.min(-edge - d[axis]);
                }
                if d[axis] >= edge {
                    travel = travel.max(edge - d[axis]);
                }
            }
            next[axis] += travel;
        }
        let moving = next != pos.0;
        if moving {
            pos.0 = next;
        }
        if status.moving != moving {
            status.moving = moving;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn small_fraction_pause_and_overload() {
        let mut c = Clock::new(64, 0.25, false);
        assert_eq!((0..64).map(|_| c.due(1. / 64.)).sum::<u64>(), 16);
        c.paused = true;
        assert_eq!(c.due(60.), 0);
        c.paused = false;
        c.speed = 1000.;
        assert_eq!(c.due(1.), 64000);
        c.record(1., 22400);
        assert_eq!(c.actual, 350.);
        c.speed = 1.;
        assert_eq!(c.due(1.), 64);
    }

    #[test]
    fn episode_lesson_and_fear_age_separately_in_world_time() {
        use base::{
            general::{GeneralKind, GeneralName},
            organism::*,
        };
        for rate in [1, 64] {
            let mut app = App::new();
            let mut time = Time::<Real>::default();
            time.advance_by(Duration::from_secs_f64(1. / f64::from(rate)));
            let mut config = Config::parse("[world]").unwrap();
            config.time.tick_rate = rate;
            app.insert_resource(time)
                .insert_resource(config)
                .add_plugins(SimulationPlugin);
            let world = app.world_mut();
            let dog = Cue::Appearance("dog outline".into());
            let witness = || {
                let mut human = Human::new(GeneralName("Witness".into()), GeneralKind::HUMAN);
                let percept = Percept {
                    description: "a four-legged shape".into(),
                    cues: [(dog.clone(), Confidence::new(100.))].into(),
                };
                human
                    .brain
                    .cognitive
                    .recognition
                    .0
                    .insert(PerceptId::Observed(1), percept);
                human
            };
            let a = world.spawn(witness()).id();
            let b = world.spawn(witness()).id();
            world.get_mut::<Learning>(a).unwrap().0.push(Experience {
                description: "a dog bit my hand at the gate".into(),
                cue: dog.clone(),
                consequence: Some(("Dogs may bite".into(), Confidence::new(90.))),
                fright: Percent::new(85.),
            });
            world.resource_mut::<Clock>().paused = true;
            advance(world);
            assert!(world.get::<Memory>(a).unwrap().entries.is_empty());
            assert_eq!(world.get::<Learning>(a).unwrap().0.len(), 1);
            world.resource_mut::<Clock>().paused = false;
            advance(world);
            assert!(world.get::<Learning>(a).unwrap().0.is_empty());
            assert_eq!(world.get::<Recall>(b).unwrap(), &Recall::default());
            let first = world.get::<Recall>(a).unwrap().clone();
            assert_eq!(
                first.reminders,
                ["Dogs may bite", "I remember: a dog bit my hand at the gate"]
            );
            assert_eq!(first.fear.value(), 85.);
            // “狗可能咬人”不是眼前对象的名字。
            assert!(
                world
                    .get::<Beliefs>(a)
                    .unwrap()
                    .current
                    .values()
                    .all(|b| b.judgment.is_none())
            );
            for _ in 0..64 {
                world.get_mut::<Recognition>(a).unwrap().set_changed();
                advance(world);
            }
            assert_eq!(world.get::<Memory>(a).unwrap().entries.len(), 1);
            assert_eq!(world.get::<Recall>(a).unwrap(), &first);

            // 跳过没有结算的中间步，依次执行每个整点的真实调度。
            let hour = world.resource::<Clock>().hour_ticks();
            for n in 1..=24 {
                world.resource_mut::<Clock>().ticks = n * hour - 1;
                if n == 14 {
                    world.resource_mut::<Clock>().paused = true;
                    advance(world);
                    assert_eq!(world.get::<Recall>(a).unwrap(), &first);
                    world.resource_mut::<Clock>().paused = false;
                }
                advance(world);
                let recall = world.get::<Recall>(a).unwrap();
                if n <= 13 {
                    assert_eq!(recall, &first);
                } else {
                    assert_eq!(recall.reminders, ["Dogs may bite"]);
                }
                let memory = world.get::<Memory>(a).unwrap();
                if n < 21 {
                    assert_eq!(
                        memory.entries[0].strength.value(),
                        100. - 5. * (n - 1) as f32
                    );
                } else {
                    assert!(memory.entries.is_empty());
                }
            }
            assert_eq!(
                world.get::<Knowledge>(a).unwrap().associations(&dog)[0]
                    .strength
                    .value(),
                88.
            );
            world.get_mut::<Knowledge>(a).unwrap().withdraw(
                &dog,
                "Dogs may bite",
                KnowledgeSource::Experience,
            );
            advance(world);
            let response = world.get::<Recall>(a).unwrap();
            assert!(response.reminders.is_empty());
            assert_eq!(response.fear.value(), 84.);
            world.get_mut::<Recognition>(a).unwrap().0.clear();
            advance(world);
            assert_eq!(world.get::<Recall>(a).unwrap(), &Recall::default());
            assert_eq!(
                world.get::<EmotionalMemory>(a).unwrap().fears[&dog].value(),
                84.
            );
        }
    }

    #[test]
    fn forward_motion_respects_torso_altitude_and_wall_extent() {
        let mut app = App::new();
        app.insert_resource(Clock::new(1, 1., false))
            .add_systems(Update, integrate);
        let world = app.world_mut();
        world.spawn(Wall {
            center: Vec3::new(-150., 100., 0.),
            half: Vec3::new(5., 100., 80.),
        });
        let id = world
            .spawn((
                PersonPosition(Vec3::Y * 10.),
                BodyPose {
                    rotation: Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
                },
                MoveIntent {
                    source: None,
                    direction: Vec2::Y,
                },
                HumanStatus::default(),
            ))
            .id();
        app.update();
        let position = app.world().get::<PersonPosition>(id).unwrap().0;
        assert!(position.abs_diff_eq(Vec3::new(-121., 10., 0.), 0.001));
        app.world_mut().get_mut::<PersonPosition>(id).unwrap().0 = Vec3::Y * 201.;
        app.update();
        assert!(
            app.world()
                .get::<PersonPosition>(id)
                .unwrap()
                .0
                .abs_diff_eq(Vec3::new(-300., 201., 0.), 0.001)
        );
    }
}
