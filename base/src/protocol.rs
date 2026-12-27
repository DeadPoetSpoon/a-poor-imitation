//! 协议 12。传输就绪后先验证身份，再开始复制游戏数据。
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
        .add_client_event::<LookInput>(Channel::Ordered)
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

/// 相对转角（弧度）。服务端会校验输入并限制生理转速。
#[derive(Event, Clone, Copy, Debug, Serialize, Deserialize)]
pub struct LookInput {
    pub delta: Vec2,
    pub free: bool,
    pub epoch: u64,
}

/// 只包含人物的体验。真实身份、判断依据、置信分数和是否存在对应实体均不下发。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Reflect)]
pub enum Impression {
    Unidentified(String),
    Reminder(String),
    Thought { description: String, guess: String },
    Identified { description: String, label: String },
}

impl std::fmt::Display for Impression {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unidentified(description) | Self::Reminder(description) => {
                f.write_str(description)
            }
            Self::Thought { description, guess } => {
                write!(f, "{description} — Could it be {guess}?")
            }
            Self::Identified { description, label } => write!(f, "{label} — {description}"),
        }
    }
}

/// 普通玩家只接收当前许可的感受和相对出生点的粗略位置。完整模拟组件另行过滤。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SelfView {
    pub id: ObjectId,
    pub name: String,
    pub position: Vec3,
    pub sight: crate::scene::Sight,
    pub moving: bool,
    pub sensations: Vec<String>,
    pub impressions: Vec<Impression>,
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
        let mut status = format!(
            "{} | {} | {}x (actual {:.2}x){}\n{}{}",
            self.world_name,
            if self.paused { "Paused" } else { "Running" },
            self.speed,
            self.actual_speed,
            time,
            actor,
            if self.creator { " | Creator" } else { "" }
        );
        if let Some(me) = &self.character {
            for offset in me.sight.offsets() {
                let local = me.sight.gaze.inverse() * offset;
                let bearing = local.x.atan2(-local.z).to_degrees();
                let side = if bearing.abs() < 10. {
                    "ahead"
                } else if bearing > 0. {
                    "right"
                } else {
                    "left"
                };
                let elevation = if offset.y > 50. {
                    "above"
                } else if offset.y < -50. {
                    "below"
                } else {
                    "near eye level"
                };
                status.push_str(&format!(
                    "\nOutline {side}, {elevation}, about {:.0} m",
                    (offset.length() / 100.).max(1.)
                ));
            }
            for impression in &me.impressions {
                status.push('\n');
                status.push_str(&impression.to_string());
            }
        }
        status
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subjective_messages_round_trip_without_debug_fields() {
        let view = PlayerView {
            character: Some(SelfView {
                id: ObjectId(6),
                name: "Observer".into(),
                position: Vec3::ZERO,
                sight: default(),
                moving: false,
                sensations: vec![],
                impressions: vec![
                    Impression::Reminder("Dogs may bite".into()),
                    Impression::Thought {
                        description: "a voice".into(),
                        guess: "Lin".into(),
                    },
                    Impression::Identified {
                        description: "a hand".into(),
                        label: "Ming".into(),
                    },
                ],
            }),
            ..Default::default()
        };
        let json = serde_json::to_string(&view).unwrap();
        let decoded: PlayerView = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, view);
        assert!(
            decoded
                .status()
                .contains("a voice — Could it be Lin?\nMing — a hand")
        );
        for field in [
            "confidence",
            "basis",
            "Imagined",
            "Observed",
            "history",
            "correct",
        ] {
            assert!(!json.contains(field));
        }
    }
}
