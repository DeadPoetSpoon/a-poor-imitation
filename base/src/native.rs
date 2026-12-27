//! 原生端只签署 world 发来的一次性挑战。客户端密钥不进入 netcode 用户数据。
use crate::{
    connection::ClientKind,
    protocol::{Challenge, Login, PlayerId, Proof},
};
use bevy::prelude::*;
use bevy_replicon::prelude::*;
use ring::signature::Ed25519KeyPair;
use serde::{Deserialize, Serialize};
use std::{fs, net::SocketAddr, path::PathBuf};

pub const CLIENT_PATH: &str = "config/client.toml";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClientConfig {
    pub address: SocketAddr,
    pub player: PlayerId,
    pub observer_key: PathBuf,
    pub console_key: PathBuf,
}

#[derive(Resource)]
pub struct NativeIdentity {
    pub player: PlayerId,
    pub address: SocketAddr,
    key: Ed25519KeyPair,
}

impl NativeIdentity {
    pub fn load(kind: ClientKind) -> Result<Self, String> {
        Self::load_in(std::path::Path::new("."), kind)
    }
    pub fn load_in(root: &std::path::Path, kind: ClientKind) -> Result<Self, String> {
        let text = fs::read_to_string(root.join(CLIENT_PATH))
            .map_err(|e| format!("{CLIENT_PATH}: {e}"))?;
        let cfg: ClientConfig = toml::from_str(&text).map_err(|e| format!("{CLIENT_PATH}: {e}"))?;
        let path = match kind {
            ClientKind::Observer => cfg.observer_key,
            ClientKind::Console => cfg.console_key,
            ClientKind::Touchpad => return Err("Use browser pairing".into()),
        };
        let bytes = fs::read(root.join(&path)).map_err(|e| format!("{}: {e}", path.display()))?;
        let key = Ed25519KeyPair::from_pkcs8(&bytes).map_err(|_| "Invalid client key")?;
        Ok(Self {
            player: cfg.player,
            address: cfg.address,
            key,
        })
    }
    pub fn proof(&self, nonce: &[u8; 32]) -> Proof {
        Proof::Native {
            player: self.player,
            signature: self.key.sign(nonce).as_ref().to_vec(),
        }
    }
}

pub fn answer(
    challenge: On<Challenge>,
    identity: Res<NativeIdentity>,
    hash: Res<ProtocolHash>,
    mut commands: Commands,
) {
    commands.client_trigger(Login {
        protocol: *hash,
        proof: identity.proof(&challenge.0),
    });
}
