//! 网络仍使用 Bevy 默认的真实时间调度。游戏系统只在 WorldStep 内运行。
use crate::{
    config::Config,
    permissions,
    population::PlayerCharacter,
    session::{Session, notify},
};
use base::{HumanStatus, MoveDirection, PersonPosition, connection::ClientKind, protocol::*};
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
            .add_systems(WorldStep, integrate)
            .add_systems(Update, advance)
            .add_observer(control)
            .add_observer(buffer)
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
    fn new(rate: u32, speed: f64, paused: bool) -> Self {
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
    pub fn elapsed(&self) -> f64 {
        self.ticks as f64 / self.rate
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

fn control(
    on: On<FromClient<Control>>,
    sessions: Query<&Session>,
    mut clock: ResMut<Clock>,
    mut intents: Query<&mut MoveIntent>,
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
    mut people: Query<(&mut PersonPosition, &MoveIntent, &mut HumanStatus)>,
) {
    let distance = 300. / clock.rate as f32;
    for (mut pos, intent, mut status) in &mut people {
        let moving = intent.direction != Vec2::ZERO;
        if moving {
            pos.0 += intent.direction * distance;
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
}
