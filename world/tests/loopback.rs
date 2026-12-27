//! 真正启动 world 子进程和无窗口客户端。配置与密钥只写入独立临时目录。
use base::{
    BasePlugin, MoveDirection, ObjectId, PROTOCOL_ID, WorldOverview,
    connection::{ClientIdentity, ClientKind},
    native::{self, NativeIdentity},
    organism::{Memory, Torso},
    protocol::*,
};
use bevy::{prelude::*, state::app::StatesPlugin};
use bevy_replicon::prelude::*;
use bevy_replicon_renet2::{
    RenetChannelsExt, RepliconRenetPlugins,
    netcode::{ClientAuthentication, NativeSocket, NetcodeClientTransport, generate_random_bytes},
    renet2::{ConnectionConfig, RenetClient},
};
use std::{
    fs,
    net::UdpSocket,
    path::Path,
    process::{Child, Command},
    thread::sleep,
    time::{Duration, Instant, SystemTime},
};

struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn launch(dir: &Path) -> Server {
    let mut server = Server(
        Command::new(env!("CARGO_BIN_EXE_world"))
            .current_dir(dir)
            .spawn()
            .unwrap(),
    );
    let deadline = Instant::now() + Duration::from_secs(5);
    while !dir.join("config/players.toml").exists() {
        assert!(server.0.try_wait().unwrap().is_none() && Instant::now() < deadline);
        sleep(Duration::from_millis(10));
    }
    server
}
fn client(dir: &Path, kind: ClientKind) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        StatesPlugin,
        base::protocol::plugins(),
        RepliconRenetPlugins,
        BasePlugin,
    ))
    .add_observer(native::answer);
    let id = NativeIdentity::load_in(dir, kind).unwrap();
    let channels = app.world().resource::<RepliconChannels>();
    let c = RenetClient::new(
        ConnectionConfig::from_channels(channels.server_configs(), channels.client_configs()),
        false,
    );
    let auth = ClientAuthentication::Unsecure {
        client_id: u64::from_le_bytes(generate_random_bytes()),
        protocol_id: PROTOCOL_ID,
        socket_id: 0,
        server_addr: id.address,
        user_data: Some(ClientIdentity::new("tester", kind).unwrap().encode()),
    };
    let transport = NetcodeClientTransport::new(
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap(),
        auth,
        NativeSocket::new(UdpSocket::bind("127.0.0.1:0").unwrap()).unwrap(),
    )
    .unwrap();
    app.insert_resource(id)
        .insert_resource(c)
        .insert_resource(transport);
    app.finish();
    app.cleanup();
    app
}
fn wait(app: &mut App, done: impl Fn(&PlayerView) -> bool) -> PlayerView {
    let start = Instant::now();
    loop {
        app.update();
        let world = app.world_mut();
        let current = world.query::<&PlayerView>().iter(world).next();
        if let Some(view) = current.filter(|v| done(v)) {
            return view.clone();
        }
        assert!(
            start.elapsed() < Duration::from_secs(6),
            "missing expected player state: {current:?}"
        );
        sleep(Duration::from_millis(10));
    }
}
fn connect_config(dir: &Path) {
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    let port = socket.local_addr().unwrap().port();
    fs::create_dir(dir.join("config")).unwrap();
    fs::write(dir.join("config/world.toml"),format!("[world]\nseed=17\n[time]\npaused=true\n[network.udp]\nport={port}\n[network.webtransport]\nenabled=false")).unwrap();
}
fn disconnect(mut app: App) {
    app.world_mut()
        .resource_mut::<NetcodeClientTransport>()
        .disconnect();
}
fn count<T: Component>(app: &mut App) -> usize {
    let w = app.world_mut();
    w.query::<&T>().iter(w).count()
}

#[test]
fn entry_pause_visibility_reconnect_and_restart() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    connect_config(dir);
    let server = launch(dir);
    let mut obs = client(dir, ClientKind::Observer);
    let before = wait(&mut obs, |v| v.paused);
    assert!(!before.creator && before.character.is_none());
    let enter = Control::Enter(Character {
        name: Some("River".into()),
        ..default()
    });
    obs.world_mut().client_trigger(enter.clone());
    obs.world_mut().client_trigger(enter);
    wait(&mut obs, |v| v.waiting && v.character.is_none());
    let mut cli = client(dir, ClientKind::Console);
    wait(&mut cli, |v| v.waiting);
    disconnect(obs);
    cli.world_mut().client_trigger(Control::Speed(0.5));
    wait(&mut cli, |v| v.paused && v.speed == 0.5);
    cli.world_mut().client_trigger(Control::Resume);
    let entered = wait(&mut cli, |v| !v.paused && v.character.is_some());
    let me = entered.character.unwrap();
    assert_eq!(me.id, ObjectId(6));
    assert_eq!(me.name, "River");
    assert_eq!(count::<ObjectId>(&mut cli), 0);
    assert_eq!(count::<Memory>(&mut cli), 0);
    assert_eq!(count::<Torso>(&mut cli), 0);
    assert_eq!(count::<WorldOverview>(&mut cli), 0);
    disconnect(cli);
    let mut obs = client(dir, ClientKind::Observer);
    let current = wait(&mut obs, |v| v.character.is_some());
    assert_eq!(current.character.as_ref().unwrap().id, me.id);
    obs.world_mut().client_trigger(MoveDirection {
        direction: Vec2::X,
        epoch: current.epoch,
    });
    wait(&mut obs, |v| {
        v.character
            .as_ref()
            .is_some_and(|p| p.position.x > me.position.x)
    });
    obs.world_mut().client_trigger(Control::Pause);
    wait(&mut obs, |v| v.paused);
    obs.world_mut().client_trigger(Control::Resume);
    let new = wait(&mut obs, |v| !v.paused && v.epoch > current.epoch);
    obs.world_mut().client_trigger(MoveDirection {
        direction: Vec2::X,
        epoch: current.epoch,
    });
    let at_rest = wait(&mut obs, |v| {
        v.actual_speed > 0. && v.character.as_ref().is_some_and(|p| !p.moving)
    });
    assert_eq!(
        new.character.unwrap().position,
        at_rest.character.unwrap().position
    );
    disconnect(obs);
    drop(server);

    // 独立于游戏进度保存身份。重启后加载服务端授予的开发权限。
    let path = dir.join("config/players.toml");
    fs::write(
        &path,
        fs::read_to_string(&path)
            .unwrap()
            .replace("creator = false", "creator = true"),
    )
    .unwrap();
    let _server = launch(dir);
    let mut cli = client(dir, ClientKind::Console);
    let view = wait(&mut cli, |v| v.creator);
    assert!(view.character.is_none());
    assert_eq!(count::<Torso>(&mut cli), 5);
    assert_eq!(count::<Memory>(&mut cli), 5);
    assert_eq!(count::<WorldOverview>(&mut cli), 1);
    disconnect(cli);
}

#[test]
fn last_disconnect_cancels_pending_entry_and_console_cannot_enter() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    connect_config(dir);
    let _server = launch(dir);
    let mut app = client(dir, ClientKind::Observer);
    wait(&mut app, |v| v.paused);
    app.world_mut().client_trigger(Control::Enter(default()));
    wait(&mut app, |v| v.waiting);
    disconnect(app);
    sleep(Duration::from_millis(200));
    let mut cli = client(dir, ClientKind::Console);
    wait(&mut cli, |v| !v.waiting);
    cli.world_mut().client_trigger(Control::Enter(default()));
    cli.world_mut().client_trigger(Control::Resume);
    let state = wait(&mut cli, |v| !v.paused && v.actual_speed > 0.);
    assert!(state.character.is_none() && !state.waiting);
    disconnect(cli);
}

#[test]
fn failed_startup_preserves_local_identity_files() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let run = |expected: &str| {
        let output = Command::new(env!("CARGO_BIN_EXE_world"))
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(!output.status.success());
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(error.contains(expected), "{error}");
        assert!(!dir.join("config/players.toml").exists());
        assert!(!dir.join("config/client.toml").exists());
    };
    run("config/world.toml");
    connect_config(dir);
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    let port = socket.local_addr().unwrap().port();
    fs::write(
        dir.join("config/world.toml"),
        format!("[world]\n[network.udp]\nport={port}\n[network.webtransport]\nenabled=false"),
    )
    .unwrap();
    run("UDP 127.0.0.1");
    drop(socket);
    fs::write(dir.join("config/observer.pk8"), b"existing").unwrap();
    run("Incomplete player configuration");
    assert_eq!(
        fs::read(dir.join("config/observer.pk8")).unwrap(),
        b"existing"
    );
}
