//! 斜俯视相机只改变呈现。转头和移动意图仍交给 world。
mod pixel;
pub(crate) use pixel::{draw, setup};

use base::protocol::{LookInput, PlayerView};
use bevy::{
    input::mouse::AccumulatedMouseMotion,
    prelude::*,
    window::{CursorGrabMode, CursorOptions},
};
use bevy_replicon::prelude::*;

#[derive(Resource, Default)]
pub(super) struct Controls {
    pub panning: bool,
    pub diagnostics: bool,
    free: bool,
    location: Vec3,
}

pub(super) fn controls(
    mut commands: Commands,
    view: Query<&PlayerView>,
    keys: Res<ButtonInput<KeyCode>>,
    (buttons, motion): (Res<ButtonInput<MouseButton>>, Res<AccumulatedMouseMotion>),
    mut cursor: Single<&mut CursorOptions>,
    time: Res<Time<Real>>,
    mut mode: ResMut<Controls>,
) {
    let current = view.single().ok();
    if keys.just_pressed(KeyCode::F3) {
        mode.diagnostics = !mode.diagnostics;
    }
    if let Some(view) = current.filter(|v| v.creator) {
        if keys.just_pressed(KeyCode::Tab) {
            mode.panning = !mode.panning;
            mode.location = Vec3::Z * 330.;
            if mode.free && mode.panning && !view.paused {
                commands.client_trigger(LookInput {
                    delta: Vec2::ZERO,
                    free: false,
                    epoch: view.epoch,
                });
                mode.free = false;
            }
        }
    } else if mode.panning {
        mode.panning = false;
    }
    let dragging = buttons.pressed(MouseButton::Right)
        && !mode.panning
        && current.is_some_and(|v| v.character.is_some() && !v.paused);
    let grab = if dragging {
        CursorGrabMode::Locked
    } else {
        CursorGrabMode::None
    };
    if cursor.grab_mode != grab {
        cursor.grab_mode = grab;
        cursor.visible = !dragging;
    }
    let axis = |plus, minus| (keys.pressed(plus) as i32 - keys.pressed(minus) as i32) as f32;
    let dt = time.delta_secs().min(0.1);
    let mut delta = Vec2::new(
        axis(KeyCode::ArrowLeft, KeyCode::ArrowRight),
        axis(KeyCode::ArrowUp, KeyCode::ArrowDown),
    ) * dt
        * 1.9;
    if dragging {
        delta -= motion.delta * 0.003;
    }
    let Some(view) = current else {
        mode.free = false;
        return;
    };
    if mode.panning {
        mode.location += Vec3::new(
            axis(KeyCode::KeyD, KeyCode::KeyA),
            0.,
            axis(KeyCode::KeyS, KeyCode::KeyW),
        )
        .normalize_or_zero()
            * 500.
            * dt;
        return;
    }
    if view.character.is_none() || view.paused {
        mode.free = false;
        return;
    }
    let free = keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    if delta != Vec2::ZERO || mode.free != free {
        commands.client_trigger(LookInput {
            delta: delta.clamp_length_max(1.5),
            free,
            epoch: view.epoch,
        });
        mode.free = free;
    }
}
