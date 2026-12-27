//! 连接实体的生命周期由传输后端管理，Player 实体不随最后一个连接消失。
use crate::{
    config::Config,
    credentials::Registry,
    network::Bound,
    permissions::{self, Audience},
};
use base::{
    connection::{ClientIdentity, ClientKind},
    protocol::*,
};
use bevy::prelude::*;
use bevy_replicon::{prelude::*, shared::backend::connected_client::NetworkId};
use bevy_replicon_renet2::{
    netcode::{NetcodeServerTransport, generate_random_bytes},
    renet2::RenetServer,
};
use std::time::{Duration, Instant};

pub struct SessionPlugin;
impl Plugin for SessionPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, init_player)
            .add_observer(connected)
            .add_observer(login)
            .add_observer(manage_devices)
            .add_systems(Update, expire);
    }
}

#[derive(Component, Default)]
pub struct Player {
    pub pending: Option<Character>,
    pub character: Option<Entity>,
}
#[derive(Component)]
#[component(immutable)]
pub struct Session {
    pub player: PlayerId,
    pub kind: ClientKind,
    pub creator: bool,
    pub device: Option<u64>,
}
#[derive(Component)]
struct Pending {
    nonce: [u8; 32],
    kind: ClientKind,
    started: Instant,
}

fn init_player(mut commands: Commands, users: Res<Registry>) {
    commands.spawn((
        Player::default(),
        users.player(),
        PlayerView::default(),
        Audience::Player(users.player()),
        Replicated,
    ));
}

fn connected(
    on: On<Add, ConnectedClient>,
    clients: Query<&NetworkId>,
    bound: Res<Bound>,
    transport: Res<NetcodeServerTransport>,
    mut server: ResMut<RenetServer>,
    mut commands: Commands,
) {
    let Ok(network) = clients.get(on.entity) else {
        return;
    };
    let id = network.get();
    let kind = transport
        .user_data(id)
        .and_then(|data| ClientIdentity::decode(&data).ok())
        .map(|v| v.kind());
    let Some(kind) = kind.filter(|kind| {
        transport.client_addr(id).is_some_and(|(index, _)| {
            (Some(index) == bound.web_index) == (*kind == ClientKind::Touchpad)
        })
    }) else {
        server.disconnect(id);
        return;
    };
    let nonce = generate_random_bytes();
    commands.entity(on.entity).insert(Pending {
        nonce,
        kind,
        started: Instant::now(),
    });
    commands.server_trigger(ToClients {
        targets: SendTargets::Single(ClientId::Client(on.entity)),
        message: Challenge(nonce),
    });
}

fn expire(pending: Query<(&NetworkId, &Pending)>, mut server: ResMut<RenetServer>) {
    for (id, p) in &pending {
        if p.started.elapsed() > Duration::from_secs(90) {
            server.disconnect(id.get());
        }
    }
}

pub fn notify(commands: &mut Commands, client: ClientId, message: Notice) {
    commands.server_trigger(ToClients {
        targets: SendTargets::Single(client),
        message,
    });
}

fn login(
    on: On<FromClient<Login>>,
    mut commands: Commands,
    pending: Query<&Pending>,
    mut users: ResMut<Registry>,
    config: Res<Config>,
    hash: Res<ProtocolHash>,
    mut disconnect: MessageWriter<DisconnectRequest>,
) {
    let Some(client) = on.client_id.entity() else {
        return;
    };
    let Ok(p) = pending.get(client) else { return };
    let mut device = None;
    let valid = on.message.protocol == *hash
        && match &on.message.proof {
            Proof::Native { player, signature } => {
                users.verify(p.kind, *player, &p.nonce, signature)
            }
            Proof::Device(token) if p.kind == ClientKind::Touchpad => {
                device = users.device(token);
                device.is_some()
            }
            Proof::Pair(code) if p.kind == ClientKind::Touchpad => {
                match users.pair(
                    code,
                    Duration::from_secs(config.security.pairing_timeout_seconds),
                ) {
                    Ok((id, token)) => {
                        device = Some(id);
                        notify(&mut commands, on.client_id, Notice::Paired(token));
                        true
                    }
                    Err(_) => false,
                }
            }
            _ => false,
        };
    commands.entity(client).remove::<Pending>();
    if !valid {
        notify(&mut commands, on.client_id, Notice::Rejected);
        disconnect.write(DisconnectRequest { client });
        return;
    }
    commands.entity(client).insert((
        Session {
            player: users.player(),
            creator: users.creator(),
            kind: p.kind,
            device,
        },
        AuthorizedClient,
    ));
    info!("Player {} verified ({:?})", users.player().0, p.kind);
}

fn manage_devices(
    on: On<FromClient<Control>>,
    sessions: Query<(Entity, &Session)>,
    mut users: ResMut<Registry>,
    mut disconnect: MessageWriter<DisconnectRequest>,
    mut commands: Commands,
) {
    let Some(client) = on.client_id.entity() else {
        return;
    };
    let Ok((_, s)) = sessions.get(client) else {
        return;
    };
    if !permissions::permits(s.kind, &on.message) {
        notify(
            &mut commands,
            on.client_id,
            Notice::Message("Not allowed for this client".into()),
        );
        return;
    }
    let text = match &on.message {
        Control::Pair => format!("Touchpad pairing code: {}", users.invite()),
        Control::Devices => users.devices(),
        Control::Revoke(id) => match users.revoke(*id) {
            Ok(()) => {
                for (entity, s) in &sessions {
                    if s.device == Some(*id) {
                        commands
                            .entity(entity)
                            .remove::<(Session, AuthorizedClient)>();
                        disconnect.write(DisconnectRequest { client: entity });
                    }
                }
                format!("Revoked device {id}")
            }
            Err(e) => e,
        },
        _ => return,
    };
    notify(&mut commands, on.client_id, Notice::Message(text));
}
