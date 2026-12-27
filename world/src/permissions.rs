//! 整个实体按受众过滤。原始人物与概览仅允许开发身份接收。
use crate::session::Session;
use base::{
    connection::ClientKind,
    protocol::{Control, PlayerId},
};
use bevy::prelude::*;
use bevy_replicon::prelude::*;

#[derive(Component)]
#[component(immutable)]
pub enum Audience {
    Creator,
    Player(PlayerId),
}

impl VisibilityFilter for Audience {
    type ClientComponent = Session;
    type Scope = Entity;
    fn is_visible(&self, _: Entity, session: Option<&Session>) -> bool {
        session.is_some_and(|s| match self {
            Self::Creator => s.creator,
            Self::Player(id) => s.player == *id,
        })
    }
}

pub fn permits(kind: ClientKind, action: &Control) -> bool {
    match action {
        Control::Enter(_) => kind == ClientKind::Observer,
        Control::Pair | Control::Devices | Control::Revoke(_) => kind != ClientKind::Touchpad,
        // 当前只支持单人模式。多人模式启用前需加入房主判断。
        Control::Pause | Control::Resume | Control::Speed(_) => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roles_are_separate_from_visibility() {
        let mut s = Session {
            player: PlayerId(1),
            kind: ClientKind::Console,
            creator: false,
            device: None,
        };
        assert!(!Audience::Creator.is_visible(Entity::PLACEHOLDER, Some(&s)));
        assert!(!Audience::Player(PlayerId(2)).is_visible(Entity::PLACEHOLDER, Some(&s)));
        assert!(Audience::Player(s.player).is_visible(Entity::PLACEHOLDER, Some(&s)));
        s.creator = true;
        assert!(Audience::Creator.is_visible(Entity::PLACEHOLDER, Some(&s)));
        assert!(!permits(s.kind, &Control::Enter(default())));
        assert!(!permits(ClientKind::Touchpad, &Control::Pair));
    }
}
