//! 协议 8。传输就绪后先验证身份，再开始复制游戏数据。
use crate::{ObjectId, organism::HairColor};
use bevy::prelude::*;
use bevy_replicon::prelude::*;
use serde::{Deserialize, Serialize};

pub fn plugins() -> impl PluginGroup {
    RepliconPlugins.set(RepliconSharedPlugin {
        auth_method: AuthMethod::Custom,
    })
}

pub(crate) fn register(app: &mut App) {
    app.add_server_event::<Challenge>(Channel::Ordered)
        .make_event_independent::<Challenge>()
        .add_server_event::<Notice>(Channel::Ordered)
        .make_event_independent::<Notice>()
        .add_client_event::<Login>(Channel::Ordered)
        .add_client_event::<Control>(Channel::Ordered)
        .replicate::<PlayerView>();
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PlayerId(pub u64);

#[derive(Event, Serialize, Deserialize)]
pub struct Challenge(pub [u8; 32]);

#[derive(Event, Serialize, Deserialize)]
pub struct Login {
    pub protocol: ProtocolHash,
    pub proof: Proof,
}

#[derive(Serialize, Deserialize)]
pub enum Proof {
    Native {
        player: PlayerId,
        signature: Vec<u8>,
    },
    Pair(String),
    Device([u8; 32]),
}

#[derive(Event, Serialize, Deserialize, Clone)]
pub enum Notice {
    Message(String),
    Paired([u8; 32]),
    Rejected,
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct Character {
    pub name: Option<String>,
    pub hair: Option<HairColor>,
    pub length_mm: Option<u16>,
}

#[derive(Event, Clone, Debug, Serialize, Deserialize)]
pub enum Control {
    Enter(Character),
    Pause,
    Resume,
    Speed(f64),
    Pair,
    Devices,
    Revoke(u64),
}

/// 普通玩家只接收当前许可的感受和相对出生点的粗略位置。完整模拟组件另行过滤。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SelfView {
    pub id: ObjectId,
    pub name: String,
    pub position: Vec2,
    pub moving: bool,
    pub sensations: Vec<String>,
}

#[derive(Component, Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlayerView {
    pub world_name: String,
    pub creator: bool,
    pub waiting: bool,
    pub character: Option<SelfView>,
    pub paused: bool,
    pub speed: f64,
    pub actual_speed: f64,
    pub epoch: u64,
    pub elapsed: Option<f64>,
}

impl PlayerView {
    pub fn status(&self) -> String {
        let actor = if let Some(me) = &self.character {
            format!(
                "{} #{} | {} | {}",
                me.name,
                me.id.0,
                if me.moving { "moving" } else { "idle" },
                if me.sensations.is_empty() {
                    "comfortable".into()
                } else {
                    me.sensations.join(", ")
                }
            )
        } else if self.waiting {
            "Waiting for resume".into()
        } else {
            "Not entered".into()
        };
        let time = self
            .elapsed
            .map(|s| format!(" | {s:.2}s"))
            .unwrap_or_default();
        format!(
            "{} | {} | {}x (actual {:.2}x){}\n{}{}",
            self.world_name,
            if self.paused { "Paused" } else { "Running" },
            self.speed,
            self.actual_speed,
            time,
            actor,
            if self.creator { " | Creator" } else { "" }
        )
    }
}
