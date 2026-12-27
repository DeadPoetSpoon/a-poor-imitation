//! `base` 是共享 crate：服务端（world）和客户端（observer）**共用**的类型与注册逻辑。
//!
//! bevy_replicon 要求两侧的组件 / 消息**注册顺序完全一致**，
//! 因此所有涉及网络的注册都集中在本 crate 的 [`BasePlugin`] 中，
//! 由 world 和 observer 各自调用一次，避免两边手写导致协议不匹配。
//!
//! 本 crate 只定义"是什么"（数据与协议），不包含任何游戏逻辑或渲染逻辑。

pub mod connection;
mod display;
pub mod general;
#[cfg(not(target_arch = "wasm32"))]
pub mod native;
pub mod organism;
pub mod protocol;
pub mod scene;

pub use organism::Human;

use bevy::{
    log::{DEFAULT_FILTER, Level, LogPlugin},
    prelude::*,
};
use bevy_replicon::prelude::*;
use general::{Bounded, GeneralKind, GeneralName};
use organism::*;
use serde::{Deserialize, Serialize};

/// 协议版本号。客户端与服务端不一致时 netcode 会拒绝连接。
/// 修改网络类型（增删组件/消息）后应当变更它。
pub const PROTOCOL_ID: u64 = 12;

/// 服务端监听端口（仅本机教学示例用）。
pub const PORT: u16 = 5000;

/// 日志级别：
///
/// - 开启 `dev` 功能时用 `DEBUG`（开发期看同步细节与系统调度）；
/// - 否则用 `INFO`（`rls` 场景即此档）。
///
/// 两者同时开启时 `dev` 优先。
pub const LOG_LEVEL: Level = if cfg!(feature = "dev") {
    Level::DEBUG
} else {
    Level::INFO
};

/// 统一的日志插件配置，由 `base` 提供给两个进程，避免两边各写一份。
///
/// - world（headless）：`MinimalPlugins` 不含 LogPlugin，直接加进插件元组；
/// - observer：`DefaultPlugins` **已包含** LogPlugin，需用
///   `DefaultPlugins.set(log_plugin())` 覆盖它，不能再单独 add 一个。
///
/// `filter` 保留 bevy 的默认降噪规则（wgpu/naga 等只报错误），
/// 真正的详细程度由 `level` 控制。
///
/// 注意：`RUST_LOG` 环境变量会覆盖这里的设置，运行时调试优先用它。
pub fn log_plugin() -> LogPlugin {
    LogPlugin {
        level: LOG_LEVEL,
        filter: DEFAULT_FILTER.to_string(),
        ..Default::default()
    }
}

/// 统一注册所有需要复制（replicate）的组件和需要传输的远程事件。
///
/// 必须在 `RepliconPlugins` 之后添加。
pub struct BasePlugin;

impl Plugin for BasePlugin {
    fn build(&self, app: &mut App) {
        protocol::register(app);
        app // 注册顺序两侧必须一致！
            .replicate::<GeneralName>()
            .replicate::<GeneralKind>()
            .replicate::<Breathing>()
            .replicate::<Locomotion>()
            .replicate::<AutonomicRegulation>()
            .replicate::<Vision>()
            .replicate::<Hearing>()
            .replicate::<Interoception>()
            .replicate::<Memory>()
            .replicate::<Face>()
            .replicate::<LeftEye>()
            .replicate::<RightEye>()
            .replicate::<LeftEar>()
            .replicate::<RightEar>()
            .replicate::<Nose>()
            .replicate::<Mouth>()
            .replicate::<Hair>()
            .replicate::<Heart>()
            .replicate::<LeftLung>()
            .replicate::<RightLung>()
            .replicate::<Stomach>()
            .replicate::<Liver>()
            .replicate::<LeftKidney>()
            .replicate::<RightKidney>()
            .replicate::<Intestines>()
            .replicate::<LeftHand>()
            .replicate::<RightHand>()
            .replicate::<LeftFoot>()
            .replicate::<RightFoot>()
            .replicate::<BodyPose>()
            .replicate::<HeadPose>()
            .replicate::<LeftEyePose>()
            .replicate::<RightEyePose>()
            .replicate::<Circulation>()
            .replicate::<Metabolism>()
            .replicate::<Hydration>()
            .replicate::<Thermoregulation>()
            .replicate::<Fatigue>()
            .replicate::<LifeState>()
            .replicate::<Consciousness>()
            .replicate::<PersonPosition>() // 复制规则：实体上的 PersonPosition 组件
            .replicate::<ObjectId>()
            .replicate::<HumanStatus>()
            .replicate::<WorldOverview>()
            .add_client_event::<MoveDirection>(Channel::Ordered)
            .register_type::<GeneralName>()
            .register_type::<GeneralKind>()
            .register_type::<Bounded<u8>>()
            .register_type::<Bounded<f32>>()
            .register_type::<BeatsPerMinute>()
            .register_type::<BreathsPerMinute>()
            .register_type::<Hertz>()
            .register_type::<Liters>()
            .register_type::<DegreesCelsius>()
            .register_type::<Watts>()
            .register_type::<MillimolesPerLiter>()
            .register_type::<Degrees>()
            .register_type::<Meters>()
            .register_type::<MetersPerSecond>()
            .register_type::<Milliliters>()
            .register_type::<MillimetersOfMercury>()
            .register_type::<MillilitersPerMinute>()
            .register_type::<Millimeters>()
            .register_type::<Newtons>()
            .register_type::<Percent>()
            .register_type::<Timestamp>()
            .register_type::<Breathing>()
            .register_type::<BreathingPhase>()
            .register_type::<Locomotion>()
            .register_type::<AutonomicRegulation>()
            .register_type::<Vision>()
            .register_type::<Hearing>()
            .register_type::<Interoception>()
            .register_type::<Memory>()
            .register_type::<MemoryEntry>()
            .register_type::<MemoryContent>()
            .register_type::<Cue>()
            .register_type::<Pattern>()
            .register_type::<Stimulus>()
            .register_type::<protocol::Impression>()
            .register_type::<PerceivedSound>()
            .register_type::<MemoryTag>()
            .register_type::<Destination>()
            .register_type::<SpeedIntent>()
            .register_type::<Face>()
            .register_type::<Expression>()
            .register_type::<Eye>()
            .register_type::<Ear>()
            .register_type::<Nose>()
            .register_type::<Mouth>()
            .register_type::<Hair>()
            .register_type::<HairColor>()
            .register_type::<Heart>()
            .register_type::<Lung>()
            .register_type::<Stomach>()
            .register_type::<Liver>()
            .register_type::<Kidney>()
            .register_type::<Intestines>()
            .register_type::<Hand>()
            .register_type::<Foot>()
            .register_type::<LeftEye>()
            .register_type::<RightEye>()
            .register_type::<LeftEar>()
            .register_type::<RightEar>()
            .register_type::<LeftLung>()
            .register_type::<RightLung>()
            .register_type::<LeftKidney>()
            .register_type::<RightKidney>()
            .register_type::<LeftHand>()
            .register_type::<RightHand>()
            .register_type::<LeftFoot>()
            .register_type::<RightFoot>()
            .register_type::<BodyPose>()
            .register_type::<HeadPose>()
            .register_type::<LeftEyePose>()
            .register_type::<RightEyePose>()
            .register_type::<Circulation>()
            .register_type::<Metabolism>()
            .register_type::<Hydration>()
            .register_type::<Thermoregulation>()
            .register_type::<Fatigue>()
            .register_type::<LifeState>()
            .register_type::<Consciousness>()
            .register_type::<PersonPosition>()
            .register_type::<ObjectId>()
            .register_type::<HumanStatus>()
            .register_type::<WorldOverview>();
    }
}

/// 脚底三维坐标，单位厘米。+Y 朝上，正前方为 -Z。
///
/// 拆分的原因：replicon 按"组件"为单位做增量复制，
/// 位置每帧都变、名字几乎不变。拆开后同步的数据量更小。
#[derive(Component, Deref, DerefMut, Serialize, Deserialize, Debug, Default, Reflect)]
#[reflect(Component)]
pub struct PersonPosition(pub Vec3);

/// 客户端 -> 服务端的移动输入。
///
/// `Event`：通过 `commands.client_trigger(...)` 发送，
/// 服务端以 `FromClient<MoveDirection>` 的形式收到（含发送者身份）。
/// `Channel::Ordered`：可靠有序，保证输入不丢、不乱序。
#[derive(Event, Serialize, Deserialize, Debug)]
pub struct MoveDirection {
    pub direction: Vec2,
    pub epoch: u64,
}

#[derive(Component, Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Reflect)]
#[reflect(Component)]
pub struct ObjectId(pub u64);

#[derive(
    Component, Serialize, Deserialize, Debug, Default, Clone, Copy, PartialEq, Eq, Reflect,
)]
#[reflect(Component)]
pub struct HumanStatus {
    pub moving: bool,
    pub owner: Option<u64>,
}

#[derive(
    Component, Serialize, Deserialize, Debug, Default, Clone, Copy, PartialEq, Eq, Reflect,
)]
#[reflect(Component)]
pub struct WorldOverview {
    pub total_connections: u32,
    pub player_connections: u32,
    pub dashboard_connections: u32,
    pub console_connections: u32,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct TouchpadConnection {
    pub address: String,
    pub certificate_hash: [u8; 32],
    pub socket_index: u8,
    pub protocol_version: u64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::prelude::AppTypeRegistry;
    use bevy::state::app::StatesPlugin;
    use bevy_replicon::shared::replication::rules::ReplicationRules;
    use std::any::TypeId;

    #[test]
    fn base_registers_observable_types_but_keeps_cognition_and_decisions_private() {
        let mut app = App::new();
        app.add_plugins((StatesPlugin, RepliconPlugins, BasePlugin));

        let entity = app
            .world_mut()
            .spawn(Human::new(GeneralName("1".into()), GeneralKind(0)))
            .id();
        let registry = app.world().resource::<AppTypeRegistry>().read();
        assert!(registry.get(TypeId::of::<Breathing>()).is_some());
        assert!(registry.get(TypeId::of::<Memory>()).is_some());
        assert!(registry.get(TypeId::of::<HeadPose>()).is_some());
        assert!(registry.get(TypeId::of::<Ear>()).is_some());
        assert!(registry.get(TypeId::of::<LeftEar>()).is_some());
        assert!(registry.get(TypeId::of::<Eye>()).is_some());
        assert!(registry.get(TypeId::of::<Lung>()).is_some());
        assert!(registry.get(TypeId::of::<Kidney>()).is_some());

        let world = app.world();
        let rules = world.resource::<ReplicationRules>();
        let private = [
            world.component_id::<Decision>().unwrap(),
            world.component_id::<Recognition>().unwrap(),
            world.component_id::<Knowledge>().unwrap(),
            world.component_id::<Reasoning>().unwrap(),
            world.component_id::<Beliefs>().unwrap(),
            world.component_id::<Learning>().unwrap(),
            world.component_id::<Recall>().unwrap(),
            world.component_id::<EmotionalMemory>().unwrap(),
        ];
        let human = world.entity(entity);
        for id in private {
            assert!(human.contains_id(id));
        }
        for id in human.archetype().iter_components() {
            let info = world.components().get_info(id).unwrap();
            let replicated = rules
                .iter()
                .any(|rule| rule.components.iter().any(|component| component.id == id));
            assert_eq!(replicated, !private.contains(&id), "{}", info.name());
            if replicated {
                assert!(
                    registry.get(info.type_id().unwrap()).is_some(),
                    "{}",
                    info.name()
                );
            }
        }
    }
}
