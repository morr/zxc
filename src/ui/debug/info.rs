use crate::ui::headline_text_bundle;

use crate::assets::FontAssets;
use bevy::diagnostic::DiagnosticsStore;

use crate::config::DebugNoiseState;
use crate::diagnostics::PATHFINDING_DURATION_MS;
use crate::diagnostics::PATHFINDING_IN_FLIGHT;
use crate::prelude::*;
use crate::ui::DebugGridState;
use crate::ui::DebugMovepathState;
use crate::ui::DebugNavmeshState;
use crate::ui::UI_WINDOWS_GAP;
use crate::ui::debug_ui_window_node;
#[derive(Component, Default)]
pub struct DebugInfoUIMarker {}

#[derive(Component, Default)]
pub struct DebugUiContainerMarker {}

#[derive(Component, Default)]
pub struct DebugUiHeadlineUIMarker {}

#[derive(Component, Default)]
pub struct DebugHelpBlockUIMarker {}

pub fn render_debug_ui_container(mut commands: Commands) {
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            row_gap: UI_WINDOWS_GAP,
            bottom: px(0.0),
            right: px(0.0),
            ..default()
        },
        DebugUiContainerMarker::default(),
    ));
}

pub fn render_debug_ui_info(
    mut commands: Commands,
    font_assets: Res<FontAssets>,
    root_ui_id: Single<Entity, With<DebugUiContainerMarker>>,
    diagnostics: Res<DiagnosticsStore>,
) {
    let mut root_ui_commands = commands.entity(*root_ui_id);

    root_ui_commands.with_children(|parent| {
        parent.spawn((
            (debug_ui_window_node::<DebugInfoUIMarker>()),
            children![
                (
                    headline_text_bundle(format_headline(&diagnostics), &font_assets),
                    DebugUiHeadlineUIMarker::default(),
                ),
                (
                    Text::new(
                        // \"r\" - rebuild map
                        "\"space\" - pause
\"=\"/\"-\" - change game speed
\"h\" - toggle help
\"g\" - toggle grid
\"p\" - cycle between noises
\"n\" - toggle navmesh
\"m\" - toggle movepath",
                    ),
                    TextFont {
                        font: font_assets.fira.clone().into(),
                        font_size: FontSize::Px(12.),
                        ..default()
                    },
                    TextColor(Color::WHITE),
                    Node {
                        margin: UiRect {
                            top: px(8.0),
                            right: px(0.0),
                            bottom: px(0.0),
                            left: px(0.0),
                        },
                        ..default()
                    },
                    DebugHelpBlockUIMarker::default(),
                )
            ],
        ));
    });
}

pub fn update_debug_ui_headline(
    diagnostics: Res<DiagnosticsStore>,
    text: Single<&mut Text, With<DebugUiHeadlineUIMarker>>,
) {
    text.into_inner()
        .set_if_neq(Text(format_headline(&diagnostics)));
}

/// Заголовок debug-панели: сколько поисков пути в полёте, среднее время поиска
/// и сколько всего сущностей в мире (последнее — от `EntityCountDiagnosticsPlugin`).
fn format_headline(diagnostics: &Res<DiagnosticsStore>) -> String {
    let in_flight = diagnostics
        .get(&PATHFINDING_IN_FLIGHT)
        .and_then(|diagnostic| diagnostic.value())
        .unwrap_or_default();
    let duration_ms = diagnostics
        .get(&PATHFINDING_DURATION_MS)
        .and_then(|diagnostic| diagnostic.average())
        .unwrap_or_default();
    let entities = diagnostics
        .get(&bevy::diagnostic::EntityCountDiagnosticsPlugin::ENTITY_COUNT)
        .and_then(|diagnostic| diagnostic.value())
        .unwrap_or_default();

    format!(
        "pathfinding: {in_flight:.0} in flight, {duration_ms:.2} ms avg\nentities: {entities:.0}"
    )
}

#[allow(clippy::too_many_arguments)]
pub fn handle_debug_info_keys(
    keys: Res<ButtonInput<KeyCode>>,
    // query: Query<Entity>,
    mut query: Query<(&mut Visibility, &mut Node), With<DebugHelpBlockUIMarker>>,

    debug_grid_state: Res<State<DebugGridState>>,
    mut next_debug_grid_state: ResMut<NextState<DebugGridState>>,

    debug_navmesh_state: Res<State<DebugNavmeshState>>,
    mut next_debug_navmesh_state: ResMut<NextState<DebugNavmeshState>>,

    debug_noise_state: Res<State<DebugNoiseState>>,
    mut next_debug_noise_state: ResMut<NextState<DebugNoiseState>>,

    debug_movepath_state: Res<State<DebugMovepathState>>,
    mut next_debug_movepath_state: ResMut<NextState<DebugMovepathState>>,
) {
    if keys.just_pressed(KeyCode::KeyH)
        && let Ok((mut visibility, mut style)) = query.single_mut()
    {
        match *visibility {
            Visibility::Hidden => {
                *visibility = Visibility::Visible;
                style.display = Display::Flex;
            }
            _ => {
                *visibility = Visibility::Hidden;
                style.display = Display::None;
            }
        }
    }

    if keys.just_pressed(KeyCode::KeyG) {
        match debug_grid_state.get() {
            DebugGridState::Visible => next_debug_grid_state.set(DebugGridState::Hidden),
            DebugGridState::Hidden => next_debug_grid_state.set(DebugGridState::Visible),
        };
    }

    if keys.just_pressed(KeyCode::KeyN) {
        next_debug_navmesh_state.set(match debug_navmesh_state.get() {
            DebugNavmeshState::Visible => DebugNavmeshState::Hidden,
            DebugNavmeshState::Hidden => DebugNavmeshState::Visible,
        });
    }

    if keys.just_pressed(KeyCode::KeyP) {
        next_debug_noise_state.set(match debug_noise_state.get() {
            DebugNoiseState::Hidden => DebugNoiseState::HeightNoise,
            DebugNoiseState::HeightNoise => DebugNoiseState::HumidityNoise,
            DebugNoiseState::HumidityNoise => DebugNoiseState::PropsNoise,
            DebugNoiseState::PropsNoise => DebugNoiseState::Hidden,
        });
    }

    if keys.just_pressed(KeyCode::KeyM) {
        match debug_movepath_state.get() {
            DebugMovepathState::Visible => {
                next_debug_movepath_state.set(DebugMovepathState::Hidden)
            }
            DebugMovepathState::Hidden => {
                next_debug_movepath_state.set(DebugMovepathState::Visible)
            }
        };
    }
}
