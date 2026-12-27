//! 配置只在启动时加载。相对路径以进程工作目录（仓库根目录）为基准。
use bevy::{log::Level, prelude::Resource};
use serde::Deserialize;
use std::{
    fs,
    net::{IpAddr, Ipv4Addr},
    path::PathBuf,
    str::FromStr,
};

pub const PATH: &str = "config/world.toml";

#[derive(Resource, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub world: Settings,
    #[serde(default)]
    pub time: Clock,
    #[serde(default)]
    pub network: Network,
    #[serde(default)]
    pub security: Security,
    #[serde(default)]
    pub logging: Logging,
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub name: String,
    pub seed: Option<u64>,
    pub initial_population: u32,
    pub mode: String,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            name: "A Poor Imitation".into(),
            seed: None,
            initial_population: 5,
            mode: "single".into(),
        }
    }
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Clock {
    pub tick_rate: u32,
    pub speed: f64,
    pub paused: bool,
}
impl Default for Clock {
    fn default() -> Self {
        Self {
            tick_rate: 64,
            speed: 1.,
            paused: false,
        }
    }
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Network {
    pub bind: IpAddr,
    pub advertise_ip: Option<IpAddr>,
    pub max_connections: usize,
    pub udp: Udp,
    pub webtransport: WebTransport,
}
impl Default for Network {
    fn default() -> Self {
        Self {
            bind: Ipv4Addr::LOCALHOST.into(),
            advertise_ip: None,
            max_connections: 16,
            udp: Udp::default(),
            webtransport: WebTransport::default(),
        }
    }
}
#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Udp {
    pub enabled: bool,
    pub port: u16,
}
impl Default for Udp {
    fn default() -> Self {
        Self {
            enabled: true,
            port: base::PORT,
        }
    }
}
#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WebTransport {
    pub enabled: bool,
    pub port: u16,
    pub certificate: PathBuf,
    pub private_key: PathBuf,
}
impl Default for WebTransport {
    fn default() -> Self {
        Self {
            enabled: true,
            port: 5001,
            certificate: "config/certs/server.crt".into(),
            private_key: "config/certs/server.key".into(),
        }
    }
}
#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Security {
    pub pairing_timeout_seconds: u64,
}
impl Default for Security {
    fn default() -> Self {
        Self {
            pairing_timeout_seconds: 300,
        }
    }
}
#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Logging {
    pub level: String,
}
impl Default for Logging {
    fn default() -> Self {
        Self {
            level: "info".into(),
        }
    }
}

impl Network {
    pub fn public_ip(&self) -> IpAddr {
        self.advertise_ip.unwrap_or(self.bind)
    }
}
impl Config {
    pub fn load() -> Result<Self, String> {
        let raw = fs::read_to_string(PATH).map_err(|e| {
            format!("{PATH}: {e}. Copy config/world.example.toml and configure transports.")
        })?;
        Self::parse(&raw).map_err(|e| format!("{PATH}: {e}"))
    }
    pub fn parse(raw: &str) -> Result<Self, String> {
        let cfg: Self = toml::from_str(raw).map_err(|e| e.to_string())?;
        if cfg.world.mode != "single" {
            return Err("world.mode currently supports single only".into());
        }
        if cfg.world.name.trim().is_empty() || cfg.world.name.chars().any(char::is_control) {
            return Err("invalid world.name".into());
        }
        if cfg.time.tick_rate == 0 || !cfg.time.speed.is_finite() || cfg.time.speed <= 0. {
            return Err("time.tick_rate and time.speed must be positive and finite".into());
        }
        if cfg.security.pairing_timeout_seconds == 0 {
            return Err("security.pairing_timeout_seconds must be positive".into());
        }
        Level::from_str(&cfg.logging.level).map_err(|_| "invalid logging.level")?;
        let n = &cfg.network;
        let (u, w) = (&n.udp, &n.webtransport);
        if !(1..=1024).contains(&n.max_connections) {
            return Err("network.max_connections must be 1..=1024 (netcode)".into());
        }
        if !u.enabled && !w.enabled {
            return Err("network: enable UDP or WebTransport".into());
        }
        if (u.enabled && u.port == 0)
            || (w.enabled && w.port == 0)
            || (u.enabled && w.enabled && u.port == w.port)
        {
            return Err("network: active ports must be nonzero and distinct".into());
        }
        let ip = n.public_ip();
        if ip.is_unspecified()
            || ip.is_multicast()
            || ip.is_ipv4() != n.bind.is_ipv4()
            || (!n.bind.is_unspecified() && ip != n.bind)
        {
            return Err("network.advertise_ip must be a reachable unicast address matching bind (required for wildcard binds)".into());
        }
        Ok(cfg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn example_and_defaults() {
        let example = Config::parse(include_str!("../../config/world.example.toml")).unwrap();
        assert_eq!(example.world.seed, Some(123456));
        let cfg = Config::parse("[world]").unwrap();
        assert_eq!(cfg.world.seed, None);
        assert_eq!(cfg.world.initial_population, 5);
        assert_eq!(cfg.time.tick_rate, 64);
        assert!(cfg.network.udp.enabled && cfg.network.webtransport.enabled);
        assert_eq!(cfg.network.max_connections, 16);
    }
    #[test]
    fn rejects_invalid_options() {
        for s in [
            "typo=3",
            "[time]\nspeed=nan",
            "[time]\nspeed=0",
            "[time]\ntick_rate=0",
            "[network]\nmax_connections=1025",
            "[network.udp]\nport=5001",
            "[network.udp]\nenabled=false\n[network.webtransport]\nenabled=false",
        ] {
            assert!(Config::parse(&format!("[world]\n{s}")).is_err(), "{s}");
        }
    }
}
