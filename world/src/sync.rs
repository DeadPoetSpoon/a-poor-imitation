//! 只向创造模式复制完整人物。每个玩家另有一个裁剪后的自身视图。
use crate::{
    config::Config,
    credentials::Registry,
    permissions::Audience,
    population::PlayerCharacter,
    session::{Player, Session},
    simulation::Clock,
};
use base::{
    HumanStatus, ObjectId, PersonPosition, WorldOverview,
    connection::ClientKind,
    general::GeneralName,
    organism::{Beliefs, Interoception, Percent, Recall},
    protocol::*,
};
use bevy::prelude::*;
use bevy_replicon::prelude::*;

pub struct SyncPlugin;
impl Plugin for SyncPlugin {
    fn build(&self, app: &mut App) {
        app.add_visibility_filter::<Audience>()
            .add_systems(Startup, |mut commands: Commands| {
                commands.spawn((WorldOverview::default(), Audience::Creator, Replicated));
            })
            .add_systems(PostUpdate, (overview, view).before(ServerSystems::Send));
    }
}

fn overview(
    sessions: Query<&Session>,
    mut overview: Single<&mut WorldOverview>,
    mut actors: Query<(&PlayerCharacter, &mut HumanStatus)>,
) {
    let mut current = WorldOverview::default();
    let mut players = std::collections::HashSet::new();
    for s in &sessions {
        current.total_connections += 1;
        players.insert(s.player);
        match s.kind {
            ClientKind::Console => current.console_connections += 1,
            ClientKind::Touchpad => current.dashboard_connections += 1,
            ClientKind::Observer => (),
        }
    }
    current.player_connections = players.len() as u32;
    overview.set_if_neq(current);
    for (actor, mut status) in &mut actors {
        if status.owner != Some(actor.player.0) {
            status.owner = Some(actor.player.0);
        }
    }
}

fn describe(s: &Interoception, fear: Percent) -> Vec<String> {
    [
        ("hungry", s.hunger),
        ("thirsty", s.thirst),
        ("breathless", s.breathlessness),
        ("in pain", s.pain),
        ("cold", s.cold),
        ("hot", s.heat),
        ("sleepy", s.sleepiness),
        ("afraid", fear),
    ]
    .into_iter()
    .filter_map(|(label, level)| {
        let value = level.value();
        if value < 15. {
            None
        } else if value < 40. {
            Some(format!("slightly {label}"))
        } else if value < 75. {
            Some(label.into())
        } else {
            Some(format!("very {label}"))
        }
    })
    .collect()
}

#[derive(bevy::ecs::query::QueryData)]
struct Perspective {
    id: &'static ObjectId,
    name: &'static GeneralName,
    pos: &'static PersonPosition,
    status: &'static HumanStatus,
    senses: &'static Interoception,
    actor: &'static PlayerCharacter,
    beliefs: &'static Beliefs,
    recall: &'static Recall,
    sight: &'static base::scene::Sight,
}

fn view(
    cfg: Res<Config>,
    users: Res<Registry>,
    clock: Res<Clock>,
    mut players: Query<(&Player, &mut PlayerView)>,
    people: Query<Perspective>,
) {
    for (player, mut view) in &mut players {
        let creator = users.creator();
        let character = player
            .character
            .and_then(|entity| people.get(entity).ok())
            .map(|person| {
                let mut impressions = crate::cognition::impressions(person.beliefs);
                impressions.extend(
                    person
                        .recall
                        .reminders
                        .iter()
                        .cloned()
                        .map(Impression::Reminder),
                );
                SelfView {
                    id: *person.id,
                    name: person.name.0.clone(),
                    position: if creator {
                        person.pos.0
                    } else {
                        ((person.pos.0 - person.actor.origin) / 10.).round() * 10.
                    },
                    sight: person.sight.clone(),
                    moving: person.status.moving,
                    sensations: describe(person.senses, person.recall.fear),
                    impressions,
                }
            });
        view.set_if_neq(PlayerView {
            world_name: cfg.world.name.clone(),
            creator,
            waiting: player.pending.is_some(),
            character,
            paused: clock.paused,
            speed: clock.speed,
            actual_speed: clock.actual,
            epoch: clock.epoch,
            elapsed: creator.then(|| clock.elapsed()),
        });
    }
}
