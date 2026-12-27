//! 仅存在于服务端的主动意图。
use crate::{
    ObjectId,
    general::{GeneralKind, GeneralName},
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Bundle, Default)]
pub struct DecisionBrain {
    pub intent: Decision,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Reflect)]
pub enum Destination {
    #[default]
    Wander,
    Name(GeneralName),
    Kind(GeneralKind),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Reflect)]
pub enum SpeedIntent {
    Accelerate,
    Keep,
    Decelerate,
}

#[derive(Component, Debug, Clone, Default, PartialEq, Serialize, Deserialize, Reflect)]
#[reflect(Component)]
pub struct Decision {
    pub destination: Option<Destination>,
    pub speed_intent: Option<SpeedIntent>,
    pub hold_breath: bool,
    pub attention_target: Option<ObjectId>,
}
