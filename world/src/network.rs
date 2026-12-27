use crate::config::Network;
use bevy::prelude::*;
use bevy_replicon::prelude::*;
use bevy_replicon_renet2::{
    RenetChannelsExt,
    netcode::{
        BoxedSocket, NativeSocket, NetcodeServerTransport, ServerAuthentication, ServerSetupConfig,
        WebTransportServer, WebTransportServerConfig,
    },
    renet2::{ConnectionConfig, RenetServer},
};
use rustls_pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject};
use std::{
    net::{SocketAddr, UdpSocket},
    time::SystemTime,
};

pub struct NetworkPlugin;
#[derive(Resource)]
pub struct Bound {
    transport: Option<NetcodeServerTransport>,
    pub web_index: Option<usize>,
    _runtime: Option<tokio::runtime::Runtime>,
}

pub fn bind(cfg: &Network) -> Result<Bound, String> {
    let mut sockets = Vec::new();
    let mut addresses = Vec::new();
    let mut runtime = None;
    let mut web_index = None;
    if cfg.udp.enabled {
        let addr = SocketAddr::new(cfg.bind, cfg.udp.port);
        let udp = UdpSocket::bind(addr).map_err(|e| format!("UDP {addr}: {e}"))?;
        sockets.push(BoxedSocket::new(
            NativeSocket::new(udp).map_err(|e| e.to_string())?,
        ));
        addresses.push(vec![SocketAddr::new(cfg.public_ip(), cfg.udp.port)]);
        info!("UDP listening on {addr}");
        if !cfg.bind.is_loopback() {
            warn!(
                "Native UDP is for trusted networks only. Use a protected tunnel on untrusted networks."
            );
        }
    }
    let web = &cfg.webtransport;
    if web.enabled {
        let listen = SocketAddr::new(cfg.bind, web.port);
        let options = WebTransportServerConfig {
            cert: CertificateDer::from_pem_file(&web.certificate)
                .map_err(|e| format!("certificate {}: {e}", web.certificate.display()))?,
            key: PrivateKeyDer::from_pem_file(&web.private_key)
                .map_err(|e| format!("private_key {}: {e}", web.private_key.display()))?,
            listen,
            max_clients: cfg.max_connections,
        };
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?;
        let socket = WebTransportServer::new(options, rt.handle().clone())
            .map_err(|e| format!("WebTransport {listen}: {e}"))?;
        web_index = Some(sockets.len());
        sockets.push(BoxedSocket::new(socket));
        addresses.push(vec![SocketAddr::new(cfg.public_ip(), web.port)]);
        runtime = Some(rt);
        info!(
            "WebTransport listening on {listen}, socket index {}",
            sockets.len() - 1
        );
    }
    let transport = NetcodeServerTransport::new_with_sockets(
        ServerSetupConfig {
            current_time: SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .map_err(|e| e.to_string())?,
            max_clients: cfg.max_connections,
            protocol_id: base::PROTOCOL_ID,
            // 传输层连接不授予复制权限。应用层挑战验证由 SessionPlugin 完成。
            authentication: ServerAuthentication::Unsecure,
            socket_addresses: addresses,
        },
        sockets,
    )
    .map_err(|e| e.to_string())?;
    Ok(Bound {
        transport: Some(transport),
        web_index,
        _runtime: runtime,
    })
}

impl Plugin for NetworkPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PreStartup, install);
    }
}
fn install(mut commands: Commands, channels: Res<RepliconChannels>, mut bound: ResMut<Bound>) {
    commands.insert_resource(RenetServer::new(ConnectionConfig::from_channels(
        channels.server_configs(),
        channels.client_configs(),
    )));
    commands.insert_resource(bound.transport.take().expect("network installed once"));
}
