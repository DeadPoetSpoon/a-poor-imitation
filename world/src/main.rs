//! 从工作区根目录运行 cargo run -p world。仅从 config/world.toml 读取启动选项。
mod cognition;
mod config;
mod credentials;
mod generation;
mod network;
mod permissions;
mod population;
mod session;
mod simulation;
mod sync;
mod vision;

use bevy::{prelude::*, state::app::StatesPlugin};
use bevy_replicon_renet2::RepliconRenetPlugins;
use std::process::ExitCode;

fn main() -> ExitCode {
    match start() {
        Ok(AppExit::Success) => ExitCode::SUCCESS,
        Ok(AppExit::Error(code)) => ExitCode::from(code.get()),
        Err(error) => {
            eprintln!("world: {error}");
            ExitCode::FAILURE
        }
    }
}

fn start() -> Result<AppExit, String> {
    if std::env::args_os().len() > 1 {
        return Err("Configure config/world.toml instead of command-line arguments".into());
    }
    let cfg = config::Config::load()?;
    let mut log = base::log_plugin();
    log.level = cfg
        .logging
        .level
        .parse()
        .map_err(|_| "invalid logging.level")?;
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins.set(bevy::app::ScheduleRunnerPlugin::run_loop(
            std::time::Duration::from_millis(2),
        )),
        StatesPlugin,
        log,
        base::protocol::plugins(),
        RepliconRenetPlugins,
        base::BasePlugin,
    ));
    // 网络必须等所有协议通道注册完毕。失败时不进入运行循环，也不改写本地身份。
    let sockets = network::bind(&cfg.network)?;
    let users = credentials::Registry::load_or_create(&cfg.network)?;
    app.insert_resource(cfg)
        .insert_resource(users)
        .insert_resource(sockets)
        .add_plugins((
            network::NetworkPlugin,
            session::SessionPlugin,
            population::PopulationPlugin,
            simulation::SimulationPlugin,
            sync::SyncPlugin,
        ));
    Ok(app.run())
}
