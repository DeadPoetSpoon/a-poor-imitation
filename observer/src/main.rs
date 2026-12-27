//! Observer 连接后按 Enter 主动入场。按 P 暂停或恢复，数字键调速，F2 申请配对。
mod hud;

use std::{
    net::{Ipv4Addr, Ipv6Addr, UdpSocket},
    time::SystemTime,
};

use base::{
    BasePlugin, HumanStatus, MoveDirection, PROTOCOL_ID, PersonPosition,
    connection::{ClientIdentity, ClientKind, DEFAULT_USERNAME},
    general::GeneralName,
    log_plugin,
    native::{self, NativeIdentity},
    organism::HairColor,
    protocol::{self, Character, Control, Notice, PlayerView},
};
use bevy::{
    color::palettes::css,
    prelude::*,
    winit::{UpdateMode::Continuous, WinitSettings},
};
use bevy_replicon::prelude::*;
use bevy_replicon_renet2::{
    RenetChannelsExt, RepliconRenetPlugins,
    netcode::{ClientAuthentication, NativeSocket, NetcodeClientTransport},
    renet2::{ConnectionConfig, RenetClient},
};

/// 与生成顺序一一对应的展示颜色（纯客户端表现，不参与网络同步）。
const COLORS: [Srgba; 3] = [css::GREEN, css::RED, css::BLUE];

/// 方块大小（逻辑像素）。
const SIZE: f32 = 50.0;

#[derive(Resource)]
struct ObserverIdentity(ClientIdentity);

#[derive(Resource, Default)]
struct Creation(Character);

#[derive(Resource, Default)]
struct Feedback {
    text: String,
    until: f64,
}

fn feedback(on: On<Notice>, mut message: ResMut<Feedback>, time: Res<Time<Real>>) {
    if let Notice::Message(text) = on.event() {
        message.text = text.clone();
        message.until = time.elapsed_secs_f64() + 15.;
    }
}

fn main() -> Result<()> {
    let mut character = Character::default();
    let mut username = DEFAULT_USERNAME.to_string();
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--username" => {
                username = arguments.next().ok_or("Missing value for --username")?;
            }
            "--name" => character.name = Some(arguments.next().ok_or("Missing name")?),
            "--hair" => {
                character.hair = Some(match arguments.next().as_deref() {
                    Some("black") => HairColor::Black,
                    Some("brown") => HairColor::Brown,
                    Some("blonde") => HairColor::Blonde,
                    Some("red") => HairColor::Red,
                    Some("gray") => HairColor::Gray,
                    _ => return Err("Expected black, brown, blonde, red or gray".into()),
                })
            }
            "--length-mm" => {
                character.length_mm = Some(arguments.next().ok_or("Missing length")?.parse()?)
            }
            "--help" | "-h" => {
                println!(
                    "observer [--username USER] [--name NAME] [--hair COLOR] [--length-mm LENGTH]"
                );
                return Ok(());
            }
            _ => return Err(format!("Unknown argument: {argument}").into()),
        }
    }
    let identity = ClientIdentity::new(&username, ClientKind::Observer)?;
    App::new()
        .insert_resource(ObserverIdentity(identity))
        .insert_resource(NativeIdentity::load(ClientKind::Observer)?)
        .insert_resource(Creation(character))
        .init_resource::<Feedback>()
        .add_plugins((
            // DefaultPlugins 已含 LogPlugin，用 .set() 把日志配置换成 base 提供的版本
            // （窗口 + 渲染 + 输入 + LogPlugin + StatesPlugin 都在 DefaultPlugins 内）。
            DefaultPlugins.set(log_plugin()),
            protocol::plugins(),
            RepliconRenetPlugins,
            BasePlugin,
            hud::HudPlugin,
        ))
        // 失焦时也保持满帧率，方便观察网络同步。
        .insert_resource(WinitSettings {
            focused_mode: Continuous,
            unfocused_mode: Continuous,
        })
        .add_systems(Startup, connect_server)
        .add_systems(OnEnter(ClientState::Disconnected), clear_connection)
        .add_systems(Update, connect_server.run_if(retry_requested))
        .add_systems(Startup, spawn_camera)
        .add_systems(OnEnter(ClientState::Connected), || {
            info!("connected to server")
        })
        .add_observer(native::answer)
        .add_observer(feedback)
        .add_observer(human_arrived)
        .add_observer(human_removed)
        .add_systems(
            Update,
            (send_input, draw_people, log_positions).run_if(in_state(ClientState::Connected)),
        )
        .run();
    Ok(())
}

fn clear_connection(
    mut commands: Commands,
    replicas: Query<Entity, With<Remote>>,
    mut feedback: ResMut<Feedback>,
) {
    for entity in &replicas {
        commands.entity(entity).try_despawn();
    }
    commands.remove_resource::<NetcodeClientTransport>();
    commands.remove_resource::<RenetClient>();
    *feedback = default();
}

fn retry_requested(
    input: Res<ButtonInput<KeyCode>>,
    state: Res<State<ClientState>>,
    client: Option<Res<RenetClient>>,
) -> bool {
    *state.get() == ClientState::Disconnected
        && client.is_none()
        && input.just_pressed(KeyCode::KeyR)
}

/// 读取本地配置中的目标地址。
///
/// 与服务端同理：必须在 `BasePlugin` 注册完通道之后读取 `RepliconChannels`。
fn connect_server(
    mut commands: Commands,
    channels: Res<RepliconChannels>,
    identity: Res<ObserverIdentity>,
    native: Res<NativeIdentity>,
) -> Result<()> {
    let server_addr = native.address;
    info!("connecting as {} to {server_addr}", identity.0.username());

    // 第二个参数 false：UDP 是不可靠底层通道（WebSocket/内存通道才传 true）。
    let client = RenetClient::new(
        ConnectionConfig::from_channels(channels.server_configs(), channels.client_configs()),
        false,
    );

    let current_time = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH)?;
    let client_id = u64::from_le_bytes(bevy_replicon_renet2::netcode::generate_random_bytes());
    let socket = if server_addr.is_ipv4() {
        UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?
    } else {
        UdpSocket::bind((Ipv6Addr::UNSPECIFIED, 0))?
    };
    let authentication = ClientAuthentication::Unsecure {
        client_id,
        protocol_id: PROTOCOL_ID,
        socket_id: 0,
        server_addr,
        user_data: Some(identity.0.encode()),
    };
    let transport =
        NetcodeClientTransport::new(current_time, authentication, NativeSocket::new(socket)?)?;

    commands.insert_resource(client);
    commands.insert_resource(transport);
    Ok(())
}

fn spawn_camera(mut commands: Commands) {
    commands.spawn(Camera2d);
}

/// 复制到达：服务端生成 Human 时，客户端世界自动出现镜像实体。
///
/// 注意 `trigger.entity` 是**本地**实体 ID——服务端和客户端的实体 ID 不同，
/// replicon 内部通过 `ServerEntityMap` 维护映射。
fn human_arrived(trigger: On<Add, HumanStatus>, people: Query<&GeneralName>) {
    if let Ok(name) = people.get(trigger.entity) {
        info!(
            "human `{}` arrived as local entity {}",
            name.0, trigger.entity
        );
    }
}

/// 服务端删除（或断开清理）实体时，镜像实体也会被移除。
fn human_removed(trigger: On<Remove, HumanStatus>) {
    info!("human entity {} removed", trigger.entity);
}

/// 读取键盘输入并发送给服务端。
///
/// 客户端**不移动**任何实体，只上报意图（输入方向），
/// 移动完全由服务端计算后再同步回来——这就是服务端权威模型。
///
/// 每帧都发（包括零向量）：消息语义是“这是我**当前**的输入状态”，
/// 而不是“请按这个方向动一下”。松开按键也要发 ZERO，
/// 否则服务端的 `MoveIntent` 会一直保持旧方向，方块停不下来。
/// 真实项目通常按固定频率（如 20Hz）采样发送以节省带宽。
fn send_input(
    mut commands: Commands,
    input: Res<ButtonInput<KeyCode>>,
    view: Single<&PlayerView>,
    creation: Res<Creation>,
) {
    if input.just_pressed(KeyCode::Enter) && view.character.is_none() && !view.waiting {
        commands.client_trigger(Control::Enter(creation.0.clone()));
    }
    if input.just_pressed(KeyCode::KeyP) {
        commands.client_trigger(if view.paused {
            Control::Resume
        } else {
            Control::Pause
        });
    }
    if input.just_pressed(KeyCode::F2) {
        commands.client_trigger(Control::Pair);
    }
    for (key, speed) in [
        (KeyCode::Digit1, 0.5),
        (KeyCode::Digit2, 1.),
        (KeyCode::Digit3, 2.),
    ] {
        if input.just_pressed(key) {
            commands.client_trigger(Control::Speed(speed));
        }
    }
    if view.paused || view.character.is_none() {
        return;
    }

    let mut direction = Vec2::ZERO;
    if input.pressed(KeyCode::KeyW) {
        direction.y += 1.0;
    }
    if input.pressed(KeyCode::KeyS) {
        direction.y -= 1.0;
    }
    if input.pressed(KeyCode::KeyA) {
        direction.x -= 1.0;
    }
    if input.pressed(KeyCode::KeyD) {
        direction.x += 1.0;
    }

    commands.client_trigger(MoveDirection {
        direction: direction.normalize_or_zero(),
        epoch: view.epoch,
    });
}

/// 表现层：把同步过来的纯数据画成方块。
///
/// Gizmos 只需要一个相机即可绘制，不需要给实体插入任何渲染组件，
/// 这样网络数据（base）与表现（observer）完全解耦。
fn draw_people(
    mut gizmos: Gizmos,
    people: Query<&PersonPosition, With<HumanStatus>>,
    view: Single<&PlayerView>,
    mut camera: Single<&mut Transform, With<Camera2d>>,
) {
    if let Some(me) = &view.character {
        camera.translation.x = me.position.x;
        camera.translation.y = me.position.y;
        gizmos.rect_2d(me.position, Vec2::splat(SIZE + 8.), css::GOLD);
        if !view.creator {
            gizmos.rect_2d(me.position, Vec2::splat(SIZE), css::GREEN);
            // 以相对网格提供位移反馈，不暴露地图中未感知到的 NPC。
            let origin = (me.position / 100.).round() * 100.;
            for n in -12..=12 {
                let offset = n as f32 * 100.;
                let color = Color::srgb(0.22, 0.24, 0.27);
                gizmos.line_2d(
                    origin + Vec2::new(offset, -1200.),
                    origin + Vec2::new(offset, 1200.),
                    color,
                );
                gizmos.line_2d(
                    origin + Vec2::new(-1200., offset),
                    origin + Vec2::new(1200., offset),
                    color,
                );
            }
        }
    }

    for (index, position) in people.iter().enumerate() {
        let color: Color = COLORS[index % COLORS.len()].into();
        gizmos.rect_2d(position.0, Vec2::splat(SIZE), color);
    }
}

type MovedHuman = (With<HumanStatus>, Changed<PersonPosition>);

/// 每帧打印同步到的位置（debug 级别，默认不显示；
/// 想观察同步效果可设置环境变量 `RUST_LOG=debug` 再运行）。
fn log_positions(people: Query<(&GeneralName, &PersonPosition), MovedHuman>) {
    for (name, position) in &people {
        debug!("`{}` is now at {:?}", name.0, position.0);
    }
}
