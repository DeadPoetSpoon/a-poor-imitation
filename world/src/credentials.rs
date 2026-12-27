//! 单人身份持久化。服务端只保存原生端公钥和浏览器凭证摘要。
use crate::config::Network;
use base::{
    connection::ClientKind,
    native::{CLIENT_PATH, ClientConfig},
    protocol::PlayerId,
};
use bevy::prelude::Resource;
use bevy_replicon_renet2::netcode::generate_random_bytes;
use ring::{
    digest,
    rand::SystemRandom,
    signature::{self, Ed25519KeyPair, KeyPair},
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    net::SocketAddr,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const USERS: &str = "config/players.toml";
const OBS: &str = "config/observer.pk8";
const CLI: &str = "config/console.pk8";

#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Device {
    id: u64,
    digest: [u8; 32],
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct PlayerRecord {
    player: PlayerId,
    creator: bool,
    observer_public: [u8; 32],
    console_public: [u8; 32],
    devices: Vec<Device>,
    next_device: u64,
}

struct Invitation {
    code: String,
    issued: Instant,
    attempts: u8,
}

#[derive(Resource)]
pub struct Registry {
    path: PathBuf,
    record: PlayerRecord,
    invitation: Option<Invitation>,
}

fn keypair() -> Result<(Vec<u8>, [u8; 32]), String> {
    let key = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new())
        .map_err(|_| "cannot create client key")?;
    let pair = Ed25519KeyPair::from_pkcs8(key.as_ref()).map_err(|_| "invalid client key")?;
    Ok((
        key.as_ref().to_vec(),
        pair.public_key().as_ref().try_into().unwrap(),
    ))
}

// 临时文件位于同一目录。首次写入禁止覆盖，设备列表更新时原子替换。
fn store(path: impl AsRef<Path>, data: &[u8], replace: bool) -> Result<(), String> {
    fn write_file(path: &Path, data: &[u8], replace: bool) -> std::io::Result<()> {
        let mut f = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
        f.write_all(data)?;
        f.as_file().sync_all()?;
        if replace {
            f.persist(path)?;
        } else {
            f.persist_noclobber(path)?;
        }
        Ok(())
    }
    let path = path.as_ref();
    write_file(path, data, replace).map_err(|e| format!("{}: {e}", path.display()))
}

fn fingerprint(value: &[u8]) -> [u8; 32] {
    digest::digest(&digest::SHA256, value)
        .as_ref()
        .try_into()
        .unwrap()
}

impl Registry {
    pub fn load_or_create(cfg: &Network) -> Result<Self, String> {
        let record = match fs::read_to_string(USERS) {
            Ok(text) => {
                toml::from_str::<PlayerRecord>(&text).map_err(|e| format!("{USERS}: {e}"))?
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                if [CLIENT_PATH, OBS, CLI]
                    .iter()
                    .any(|p| Path::new(p).exists())
                {
                    return Err("Incomplete player configuration. Restore matching files in config/ before restarting.".into());
                }
                let (obs, observer_public) = keypair()?;
                let (cli, console_public) = keypair()?;
                let player = PlayerId(1);
                let record = PlayerRecord {
                    player,
                    creator: false,
                    observer_public,
                    console_public,
                    devices: vec![],
                    next_device: 1,
                };
                let client = ClientConfig {
                    player,
                    address: SocketAddr::new(cfg.public_ip(), cfg.udp.port),
                    observer_key: OBS.into(),
                    console_key: CLI.into(),
                };
                let server_text = toml::to_string_pretty(&record).map_err(|e| e.to_string())?;
                let client_text = toml::to_string_pretty(&client).map_err(|e| e.to_string())?;
                store(OBS, &obs, false)?;
                store(CLI, &cli, false)?;
                store(CLIENT_PATH, client_text.as_bytes(), false)?;
                store(USERS, server_text.as_bytes(), false)?;
                record
            }
            Err(e) => return Err(format!("{USERS}: {e}")),
        };
        if record.observer_public == record.console_public
            || record.player.0 == 0
            || record.next_device == 0
            || record
                .devices
                .iter()
                .any(|d| d.id == 0 || d.id >= record.next_device)
        {
            return Err("Invalid player record in config/players.toml".into());
        }
        Ok(Self {
            path: USERS.into(),
            record,
            invitation: None,
        })
    }
    pub fn player(&self) -> PlayerId {
        self.record.player
    }
    pub fn creator(&self) -> bool {
        self.record.creator
    }

    pub fn verify(&self, kind: ClientKind, id: PlayerId, nonce: &[u8; 32], sig: &[u8]) -> bool {
        let key = match kind {
            ClientKind::Observer => self.record.observer_public,
            ClientKind::Console => self.record.console_public,
            _ => return false,
        };
        self.player() == id
            && signature::UnparsedPublicKey::new(&signature::ED25519, key)
                .verify(nonce, sig)
                .is_ok()
    }
    pub fn invite(&mut self) -> String {
        let code = format!(
            "{:08}",
            u64::from_le_bytes(generate_random_bytes()) % 100_000_000
        );
        self.invitation = Some(Invitation {
            code: code.clone(),
            issued: Instant::now(),
            attempts: 0,
        });
        code
    }
    fn consume(&mut self, code: &str, timeout: Duration) -> bool {
        let Some(mut invite) = self.invitation.take() else {
            return false;
        };
        if invite.issued.elapsed() >= timeout {
            return false;
        }
        if code == invite.code {
            return true;
        }
        invite.attempts += 1;
        if invite.attempts < 5 {
            self.invitation = Some(invite);
        }
        false
    }
    fn update(&mut self, next: PlayerRecord) -> Result<(), String> {
        let text = toml::to_string_pretty(&next).map_err(|e| e.to_string())?;
        store(&self.path, text.as_bytes(), true)?;
        self.record = next;
        Ok(())
    }
    pub fn pair(&mut self, code: &str, timeout: Duration) -> Result<(u64, [u8; 32]), String> {
        if !self.consume(code, timeout) {
            return Err("Invalid or expired code".into());
        }
        let mut next = self.record.clone();
        let id = next.next_device;
        next.next_device = id.checked_add(1).ok_or("Device limit reached")?;
        let token = generate_random_bytes();
        next.devices.push(Device {
            id,
            digest: fingerprint(&token),
        });
        self.update(next)?;
        Ok((id, token))
    }
    pub fn device(&self, token: &[u8; 32]) -> Option<u64> {
        let hash = fingerprint(token);
        self.record
            .devices
            .iter()
            .find(|d| d.digest == hash)
            .map(|d| d.id)
    }
    pub fn devices(&self) -> String {
        format!(
            "Paired devices: {:?}",
            self.record.devices.iter().map(|d| d.id).collect::<Vec<_>>()
        )
    }
    pub fn revoke(&mut self, id: u64) -> Result<(), String> {
        let mut next = self.record.clone();
        next.devices.retain(|d| d.id != id);
        if next.devices.len() == self.record.devices.len() {
            return Err("Unknown device".into());
        }
        self.update(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn credentials_are_bound_to_role_and_challenge() {
        let (key, observer_public) = keypair().unwrap();
        let (_, console_public) = keypair().unwrap();
        let mut users = Registry {
            path: PathBuf::new(),
            record: PlayerRecord {
                player: PlayerId(1),
                creator: false,
                observer_public,
                console_public,
                devices: vec![],
                next_device: 1,
            },
            invitation: None,
        };
        let sig = Ed25519KeyPair::from_pkcs8(&key).unwrap().sign(&[1; 32]);
        assert!(users.verify(ClientKind::Observer, PlayerId(1), &[1; 32], sig.as_ref()));
        assert!(!users.verify(ClientKind::Console, PlayerId(1), &[1; 32], sig.as_ref()));
        assert!(!users.verify(ClientKind::Observer, PlayerId(1), &[2; 32], sig.as_ref()));
        let code = users.invite();
        assert!(users.consume(&code, Duration::from_secs(300)));
        assert!(!users.consume(&code, Duration::from_secs(300)));
        let expired = users.invite();
        assert!(!users.consume(&expired, Duration::ZERO));
    }

    #[test]
    fn paired_devices_survive_restart_and_revoke_independently() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("players.toml");
        let mut users = Registry {
            path: path.clone(),
            record: PlayerRecord {
                player: PlayerId(1),
                creator: false,
                observer_public: keypair().unwrap().1,
                console_public: keypair().unwrap().1,
                devices: vec![],
                next_device: 1,
            },
            invitation: None,
        };
        let reload = || Registry {
            path: path.clone(),
            record: toml::from_str(&fs::read_to_string(&path).unwrap()).unwrap(),
            invitation: None,
        };
        let ttl = Duration::from_secs(300);
        let code = users.invite();
        for _ in 0..5 {
            assert!(users.pair("wrong", ttl).is_err());
        }
        assert!(users.pair(&code, ttl).is_err());
        let code = users.invite();
        let (first, phone) = users.pair(&code, ttl).unwrap();
        assert!(users.pair(&code, ttl).is_err());
        let code = users.invite();
        let (second, tablet) = users.pair(&code, ttl).unwrap();
        let mut users = reload();
        assert_eq!(users.device(&phone), Some(first));
        assert_eq!(users.device(&tablet), Some(second));
        users.revoke(first).unwrap();
        assert!(users.revoke(first).is_err());
        let users = reload();
        assert_eq!(users.device(&phone), None);
        assert_eq!(users.device(&tablet), Some(second));
        assert!(users.record.next_device > second);
    }
}
