use crate::{
    config::Config,
    generation::{self, Generator},
    permissions::{self, Audience},
    session::{Player, Session, notify},
    simulation::{Clock, MoveIntent},
};
use base::{
    HumanStatus, ObjectId, PersonPosition,
    protocol::*,
    scene::{ENTRY, PARTITION, Sight},
};
use bevy::prelude::*;
use bevy_replicon::prelude::*;
use bevy_replicon_renet2::netcode::generate_random_bytes;

pub struct PopulationPlugin;
impl Plugin for PopulationPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Population>()
            .add_systems(Startup, initialize)
            .add_observer(request_entry)
            .add_observer(cancel_on_disconnect)
            .add_systems(Update, admit.before(crate::simulation::advance));
    }
}
#[derive(Component)]
pub struct PlayerCharacter {
    pub player: PlayerId,
    pub origin: Vec3,
}

#[derive(Resource, Default)]
struct Population {
    last_id: u64,
}

impl Population {
    fn spawn(
        &mut self,
        commands: &mut Commands,
        generator: &mut Generator,
        options: &Character,
        player: bool,
    ) -> (Entity, Vec3) {
        self.last_id = self
            .last_id
            .checked_add(1)
            .expect("object id space exhausted");
        let (mut human, mut pos) = generator.generate(options);
        if player {
            pos = ENTRY;
            human.body.head.pose.rotation = Quat::from_rotation_x(crate::vision::REST_PITCH);
        } else {
            // 首排分散在视线两侧，保留种子决定的行内位置和朝向。
            let index = self.last_id - 1;
            let lane = [0., -1., 1., -2., 2.][(index % 5) as usize];
            let yaw = std::f32::consts::PI + pos.x * 0.0015;
            human.body.pose.rotation = Quat::from_rotation_y(yaw);
            pos.x = lane * 146. + pos.x * 0.065;
            pos.z = pos.z * 0.58 - (index / 5) as f32 * 320.;
        }
        let entity = commands
            .spawn((
                human,
                ObjectId(self.last_id),
                PersonPosition(pos),
                HumanStatus::default(),
                crate::vision::Tracking::default(),
                Sight::default(),
                Audience::Creator,
                Replicated,
            ))
            .id();
        (entity, pos)
    }
}

fn initialize(mut commands: Commands, mut population: ResMut<Population>, cfg: Res<Config>) {
    let seed = cfg
        .world
        .seed
        .unwrap_or_else(|| u64::from_le_bytes(generate_random_bytes()));
    commands.spawn(PARTITION);
    let mut generator = Generator::new(seed);
    for _ in 0..cfg.world.initial_population {
        population.spawn(&mut commands, &mut generator, &Character::default(), false);
    }
    commands.insert_resource(generator);
    info!(
        "{} ready: {} NPCs, seed {seed}, {} Hz",
        cfg.world.name, cfg.world.initial_population, cfg.time.tick_rate
    );
}

fn request_entry(
    on: On<FromClient<Control>>,
    sessions: Query<&Session>,
    mut players: Query<(&PlayerId, &mut Player)>,
    mut commands: Commands,
) {
    let Control::Enter(options) = &on.message else {
        return;
    };
    let Some(client) = on.client_id.entity() else {
        return;
    };
    let Ok(session) = sessions.get(client) else {
        return;
    };
    if !permissions::permits(session.kind, &on.message) {
        return;
    }
    let Some((_, mut player)) = players.iter_mut().find(|(id, _)| **id == session.player) else {
        return;
    };
    let message = if player.character.is_some() {
        "Already entered"
    } else if player.pending.is_some() {
        "Entry pending"
    } else if !generation::valid(options) {
        "Invalid character settings"
    } else {
        player.pending = Some(options.clone());
        "Entry accepted"
    };
    notify(&mut commands, on.client_id, Notice::Message(message.into()));
}

fn cancel_on_disconnect(
    on: On<Remove, Session>,
    sessions: Query<(Entity, &Session)>,
    mut players: Query<(&PlayerId, &mut Player)>,
) {
    let Ok((_, leaving)) = sessions.get(on.entity) else {
        return;
    };
    if !sessions
        .iter()
        .any(|(e, s)| e != on.entity && s.player == leaving.player)
    {
        for (id, mut p) in &mut players {
            if *id == leaving.player {
                p.pending = None;
            }
        }
    }
}

fn admit(
    mut commands: Commands,
    mut players: Query<(&PlayerId, &mut Player)>,
    clock: Res<Clock>,
    mut population: ResMut<Population>,
    mut generator: ResMut<Generator>,
) {
    if clock.paused {
        return;
    }
    for (id, mut p) in &mut players {
        if p.character.is_some() || p.pending.is_none() {
            continue;
        }
        if let Some(options) = p.pending.take() {
            let (entity, origin) = population.spawn(&mut commands, &mut generator, &options, true);
            commands.entity(entity).insert((
                PlayerCharacter {
                    player: *id,
                    origin,
                },
                MoveIntent::default(),
                crate::vision::LookIntent::default(),
            ));
            p.character = Some(entity);
        }
    }
}
