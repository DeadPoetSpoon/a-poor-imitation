use std::time::Duration;

use base::{native::NativeIdentity, protocol::PlayerView};
use bevy::{
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    prelude::*,
    time::common_conditions::on_real_timer,
};
use bevy_replicon::prelude::*;
use bevy_replicon_renet2::renet2::RenetClient;

pub(super) struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(FrameTimeDiagnosticsPlugin::default())
            .add_systems(Startup, spawn_hud)
            .add_systems(
                PostUpdate,
                update_hud.run_if(on_real_timer(Duration::from_millis(250))),
            );
    }
}

#[derive(Component)]
struct HudText;

fn spawn_hud(mut commands: Commands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: px(12),
                left: px(12),
                max_width: percent(100),
                padding: UiRect::all(px(12)),
                border: UiRect::all(px(2)),
                ..default()
            },
            BorderColor::all(Color::srgb_u8(212, 190, 125)),
            BackgroundColor(Color::srgba(0.075, 0.114, 0.178, 0.93)),
        ))
        .with_children(|parent| {
            parent.spawn((
                HudText,
                Text::new("OBSERVER\nStarting..."),
                TextFont::from_font_size(16.0),
                TextColor(Color::srgb(0.87, 0.92, 0.97)),
            ));
        });
}

fn update_hud(
    (mode, diagnostics): (Res<super::view::Controls>, Res<DiagnosticsStore>),
    state: Res<State<ClientState>>,
    client: Option<Res<RenetClient>>,
    native: Res<NativeIdentity>,
    view: Query<&PlayerView>,
    (feedback, time): (Res<super::Feedback>, Res<Time<Real>>),
    mut text: Single<&mut Text, With<HudText>>,
) {
    let fps = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|diagnostic| diagnostic.smoothed())
        .map_or_else(|| "--".into(), |value| format!("{value:.0}"));
    let frame_time = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FRAME_TIME)
        .and_then(|diagnostic| diagnostic.smoothed())
        .map_or_else(|| "--".into(), |value| format!("{value:.2}"));
    let connected = *state.get() == ClientState::Connected;
    let network = client
        .as_ref()
        .filter(|_| connected)
        .map(|client| client.network_info())
        .map_or_else(
            || "RTT: -- ms | Loss: --%\nTX: -- KiB/s | RX: -- KiB/s".into(),
            |info| {
                format!(
                    "RTT: {:.1} ms | Loss: {:.1}%\nTX: {:.2} KiB/s | RX: {:.2} KiB/s",
                    info.rtt * 1000.0,
                    info.packet_loss * 100.0,
                    info.bytes_sent_per_second / 1024.0,
                    info.bytes_received_per_second / 1024.0,
                )
            },
        );
    let status = if connected {
        view.single()
            .map(PlayerView::status)
            .unwrap_or_else(|_| "Verifying identity...".into())
    } else {
        "Waiting for connection | R: retry when disconnected".into()
    };
    let message = if time.elapsed_secs_f64() < feedback.until {
        &feedback.text
    } else {
        ""
    };
    let mut panel = if mode.diagnostics {
        format!(
            "FPS: {fps} | Frame: {frame_time} ms | {:?} {}\n{network}\n{status}\n1/2/3: speed | F2: pair",
            state.get(),
            native.address
        )
    } else if let Ok(view) = view.single() {
        let note = if view.paused {
            "PAUSED [P]"
        } else {
            "[P] Pause"
        };
        let camera = if mode.panning {
            "MAP   WASD pan"
        } else if view.waiting {
            "WAITING   /   P to resume"
        } else if view.character.is_none() {
            "ENTER   /   Join world"
        } else {
            "WASD move   F3 info"
        };
        let extra = if view.creator { "   Tab camera" } else { "" };
        let mut panel = format!("{note}    {camera}{extra}");
        if !mode.panning {
            panel.push_str("\nRMB / arrows look   Alt peek");
        }
        if let Some(me) = &view.character {
            if !me.sight.awake {
                panel.push_str("\nNo visual input");
            }
            for sensations in me.sensations.chunks(3) {
                panel.push('\n');
                panel.push_str(&sensations.join(", "));
            }
            let mut seen = std::collections::BTreeSet::new();
            for impression in &me.impressions {
                use base::protocol::Impression;
                let line = match impression {
                    Impression::Unidentified(_) => continue,
                    Impression::Thought { guess, .. } if guess == "person" => {
                        "Is that someone?".to_string()
                    }
                    Impression::Thought { guess, .. } => format!("Could it be {guess}?"),
                    Impression::Identified { label, .. } => label.clone(),
                    Impression::Reminder(text) => text.clone(),
                };
                if seen.insert(line.clone()) {
                    panel.push_str(&format!("\n{line}"));
                    if seen.len() == 3 {
                        break;
                    }
                }
            }
        }
        panel
    } else {
        status
    };
    if !message.is_empty() && message != "Entry accepted" {
        panel.push_str(&format!("\n{message}"));
    }
    text.0 = panel.replace('—', "-");
}
