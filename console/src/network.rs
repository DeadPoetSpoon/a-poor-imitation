use std::{
    net::{Ipv4Addr, Ipv6Addr, UdpSocket},
    sync::{Mutex, mpsc},
    time::{Duration, Instant, SystemTime},
};

use base::{
    BasePlugin, ObjectId, PROTOCOL_ID,
    connection::ClientKind,
    general::GeneralName,
    native::{self, NativeIdentity},
    protocol::{self, Notice, PlayerView},
};
use bevy::{app::ScheduleRunnerPlugin, prelude::*};
use bevy_replicon::prelude::*;
use bevy_replicon_renet2::{
    RenetChannelsExt, RepliconRenetPlugins,
    netcode::{
        ClientAuthentication, NativeSocket, NetcodeClientTransport, NetcodeTransportError,
        generate_random_bytes,
    },
    renet2::{ConnectionConfig, RenetClient},
};

use crate::command::{Command, ConnectionTarget, HELP};
use crate::peek::peek;

pub enum Request {
    Execute(Command, mpsc::Sender<Reply>),
    Status(mpsc::Sender<Reply>),
}

pub struct Reply {
    pub output: Result<String, String>,
    pub connection: Option<String>,
}

#[derive(Resource)]
struct Inbox(Mutex<mpsc::Receiver<Request>>);

struct PendingConnection {
    started: Instant,
    reply: mpsc::Sender<Reply>,
}

#[derive(Resource, Default)]
struct Session {
    target: Option<ConnectionTarget>,
    pending: Option<PendingConnection>,
    control: Option<PendingConnection>,
    notice: Option<String>,
    transport_error: Option<String>,
}

pub fn run(receiver: mpsc::Receiver<Request>) {
    App::new()
        .add_plugins((
            MinimalPlugins.set(ScheduleRunnerPlugin::run_loop(Duration::from_millis(16))),
            bevy::state::app::StatesPlugin,
            protocol::plugins(),
            RepliconRenetPlugins,
            BasePlugin,
        ))
        .add_observer(native::answer)
        .add_observer(notice)
        .insert_resource(Inbox(Mutex::new(receiver)))
        .init_resource::<Session>()
        .add_systems(Update, (capture_transport_errors, update_console).chain())
        .run();
}

fn notice(on: On<Notice>, mut session: ResMut<Session>) {
    let Notice::Message(text) = on.event() else {
        return;
    };
    if let Some(pending) = session.control.take() {
        let _ = pending.reply.send(Reply {
            output: Ok(text.clone()),
            connection: session.target.as_ref().map(ToString::to_string),
        });
    }
}

fn capture_transport_errors(
    mut errors: MessageReader<NetcodeTransportError>,
    mut session: ResMut<Session>,
) {
    for error in errors.read() {
        if let NetcodeTransportError::IO(error) = error
            && matches!(
                error.kind(),
                std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted
            )
        {
            continue;
        }
        if session.target.is_some() {
            session.transport_error = Some(error.to_string());
        }
    }
}

fn update_console(world: &mut World) {
    update_connection(world);
    if world
        .resource::<Session>()
        .control
        .as_ref()
        .is_some_and(|c| c.started.elapsed() > Duration::from_secs(5))
    {
        let pending = world.resource_mut::<Session>().control.take().unwrap();
        respond(world, pending.reply, Err("Command timed out".into()));
    }
    let request = world.resource::<Inbox>().0.lock().unwrap().try_recv();
    match request {
        Ok(Request::Status(sender)) => {
            let notice = world.resource_mut::<Session>().notice.take();
            respond(world, sender, Ok(notice.unwrap_or_default()));
        }
        Ok(Request::Execute(command, sender)) => match command {
            Command::Connect(mut target) => {
                if world.resource::<Session>().target.is_some() {
                    respond(
                        world,
                        sender,
                        Err("Already connected. Run disconnect first.".into()),
                    );
                    return;
                }
                let identity = match NativeIdentity::load(ClientKind::Console) {
                    Ok(id) => id,
                    Err(e) => {
                        respond(world, sender, Err(e));
                        return;
                    }
                };
                if target.configured_address {
                    target.address = identity.address;
                }
                world.insert_resource(identity);
                match make_connection(&target, world.resource::<RepliconChannels>()) {
                    Ok((client, transport)) => {
                        world.insert_resource(client);
                        world.insert_resource(transport);
                        let mut session = world.resource_mut::<Session>();
                        session.target = Some(target);
                        session.pending = Some(PendingConnection {
                            started: Instant::now(),
                            reply: sender,
                        });
                    }
                    Err(error) => respond(world, sender, Err(error)),
                }
            }
            Command::Status | Command::List => {
                let output = match world.query::<&PlayerView>().iter(world).next() {
                    None => Err("Not connected".into()),
                    Some(view) if matches!(command, Command::Status) || !view.creator => {
                        Ok(view.status())
                    }
                    Some(_) => {
                        let mut people: Vec<_> = world
                            .query::<(&ObjectId, &GeneralName, &base::HumanStatus)>()
                            .iter(world)
                            .map(|(id, name, _)| (id.0, name.0.clone()))
                            .collect();
                        people.sort();
                        Ok(people
                            .into_iter()
                            .map(|(id, name)| format!("#{id} {name}"))
                            .collect::<Vec<_>>()
                            .join("\n"))
                    }
                };
                respond(world, sender, output);
            }
            Command::Control(control) => {
                if world.query::<&PlayerView>().iter(world).next().is_none() {
                    respond(world, sender, Err("Not connected".into()));
                    return;
                }
                world.resource_mut::<Session>().control = Some(PendingConnection {
                    started: Instant::now(),
                    reply: sender,
                });
                world.client_trigger(control);
            }
            Command::Peek { name, mode } => {
                let output = if world.resource::<Session>().target.is_none() {
                    Err("Not connected. Run connect first.".into())
                } else {
                    match world.query::<&PlayerView>().iter(world).next() {
                        Some(view) if !view.creator => {
                            if view.character.as_ref().is_some_and(|me| me.name == name) {
                                Ok(view.status())
                            } else {
                                Err("No visible person with that name".into())
                            }
                        }
                        _ => peek(world, name, mode),
                    }
                };
                respond(world, sender, output);
            }
            Command::Disconnect => {
                close_connection(world);
                respond(world, sender, Ok("Disconnected.".into()));
            }
            Command::Help => respond(world, sender, Ok(HELP.into())),
            Command::Exit => {
                close_connection(world);
                respond(world, sender, Ok("Bye.".into()));
                world.write_message(AppExit::Success);
            }
        },
        Err(mpsc::TryRecvError::Disconnected) => {
            close_connection(world);
            world.write_message(AppExit::Success);
        }
        Err(mpsc::TryRecvError::Empty) => {}
    }
}

fn respond(world: &World, sender: mpsc::Sender<Reply>, output: Result<String, String>) {
    let _ = sender.send(Reply {
        output,
        connection: world
            .resource::<Session>()
            .target
            .as_ref()
            .map(ToString::to_string),
    });
}

fn make_connection(
    target: &ConnectionTarget,
    channels: &RepliconChannels,
) -> Result<(RenetClient, NetcodeClientTransport), String> {
    let current_time = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_err(|error| error.to_string())?;
    let socket = if target.address.is_ipv4() {
        UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))
    } else {
        UdpSocket::bind((Ipv6Addr::UNSPECIFIED, 0))
    }
    .map_err(|error| error.to_string())?;
    let authentication = ClientAuthentication::Unsecure {
        client_id: u64::from_le_bytes(generate_random_bytes()),
        protocol_id: PROTOCOL_ID,
        socket_id: 0,
        server_addr: target.address,
        user_data: Some(target.identity.encode()),
    };
    let socket = NativeSocket::new(socket).map_err(|error| error.to_string())?;
    let transport = NetcodeClientTransport::new(current_time, authentication, socket)
        .map_err(|error| error.to_string())?;
    let client = RenetClient::new(
        ConnectionConfig::from_channels(channels.server_configs(), channels.client_configs()),
        false,
    );
    Ok((client, transport))
}

fn update_connection(world: &mut World) {
    if world.resource::<Session>().target.is_none() {
        return;
    }
    let transport_error = world.resource_mut::<Session>().transport_error.take();
    let disconnected = transport_error.is_some()
        || world
            .get_resource::<RenetClient>()
            .is_none_or(|client| client.is_disconnected())
        || world
            .get_resource::<NetcodeClientTransport>()
            .is_none_or(|transport| {
                transport.is_disconnected()
                    || transport.time_since_last_received_packet() >= Duration::from_secs(10)
            });
    let timed_out = world
        .resource::<Session>()
        .pending
        .as_ref()
        .is_some_and(|pending| pending.started.elapsed() >= Duration::from_secs(10));
    if disconnected || timed_out {
        let reason = if let Some(error) = transport_error {
            format!("Disconnected: {error}")
        } else if timed_out {
            "Connection timed out after 10 seconds.".into()
        } else {
            let detail = world
                .get_resource::<NetcodeClientTransport>()
                .and_then(|transport| transport.disconnect_reason())
                .map(|reason| format!("{reason:?}"))
                .or_else(|| {
                    world
                        .get_resource::<RenetClient>()
                        .and_then(|client| client.disconnect_reason())
                        .map(|reason| format!("{reason:?}"))
                })
                .unwrap_or_else(|| "Connection closed".into());
            format!("Disconnected: {detail}")
        };
        let pending = world.resource_mut::<Session>().pending.take();
        close_connection(world);
        if let Some(pending) = pending {
            respond(world, pending.reply, Err(reason));
        } else {
            world.resource_mut::<Session>().notice = Some(reason);
        }
        return;
    }
    let ready = *world.resource::<State<ClientState>>().get() == ClientState::Connected
        && world.query::<&PlayerView>().iter(world).next().is_some();
    if ready {
        let pending = world.resource_mut::<Session>().pending.take();
        if let Some(pending) = pending {
            let target = world.resource::<Session>().target.as_ref().unwrap();
            respond(
                world,
                pending.reply,
                Ok(format!("Connected to {target}. World synchronized.")),
            );
        }
    }
}

fn close_connection(world: &mut World) {
    if let Some(p) = world.resource_mut::<Session>().control.take() {
        let _ = p.reply.send(Reply {
            output: Err("Disconnected".into()),
            connection: None,
        });
    }
    if let Some(mut transport) = world.get_resource_mut::<NetcodeClientTransport>() {
        transport.disconnect();
    }
    world.remove_resource::<NetcodeClientTransport>();
    world.remove_resource::<RenetClient>();
    world
        .resource_mut::<NextState<ClientState>>()
        .set(ClientState::Disconnected);
    let entities: Vec<_> = world
        .query_filtered::<Entity, With<Remote>>()
        .iter(world)
        .collect();
    for entity in entities {
        world.despawn(entity);
    }
    world.resource_mut::<Session>().target = None;
    world.resource_mut::<Session>().transport_error = None;
}
