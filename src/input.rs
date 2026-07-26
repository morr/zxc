use bevy::picking::hover::HoverMap;
use bevy::window::PrimaryWindow;

use crate::camera::FloorCamera;
use crate::map::WorldTranslationHelper;
use crate::navigation::Navmesh;
use crate::prelude::*;
pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HoveredGridTile>();

        // UI-пикинг только для узлов, явно помеченных `Pickable` (и камеры с
        // `UiPickingCamera`, см. `spawn_camera`). Иначе информационные панели
        // (hovered/selected/items-stock/…) попадают в `HoverMap` и гейт в
        // `mouse_input` съедает мировой ввод: панель разворачивается прямо под
        // курсором и блокирует и hover, и клик по тому, что под ней.
        app.insert_resource(UiPickingSettings {
            require_markers: true,
        });

        #[cfg(feature = "bevy_egui")]
        {
            app.init_resource::<EguiWantsFocus>()
                .add_systems(PostUpdate, check_egui_wants_focus)
                .add_systems(
                    Update,
                    mouse_input
                        .run_if(in_state(AppState::Playing))
                        .run_if(resource_equals(EguiWantsFocus(false))),
                );
        }

        #[cfg(not(feature = "bevy_egui"))]
        app.add_systems(Update, mouse_input.run_if(in_state(AppState::Playing)));
    }
}

#[derive(Resource, Deref, DerefMut, Default)]
pub struct HoveredGridTile(pub Option<IVec2>);

#[derive(Event, Debug)]
pub struct HoverEvent(pub IVec2);

#[derive(Event, Debug)]
pub struct ClickStage0Event(pub IVec2);

#[derive(Event, Debug)]
pub struct ClickStage1Event(pub IVec2);

#[derive(Resource, Deref, DerefMut, PartialEq, Eq, Default)]
#[cfg(feature = "bevy_egui")]
struct EguiWantsFocus(bool);

// https://github.com/johanhelsing/bevy_pancam/blob/main/src/lib.rs#L44C1-L58C2
#[cfg(feature = "bevy_egui")]
fn check_egui_wants_focus(
    mut contexts: Query<&mut bevy_egui::EguiContext>,
    mut wants_focus: ResMut<EguiWantsFocus>,
) {
    let ctx = contexts.iter_mut().next();
    let new_wants_focus = if let Some(ctx) = ctx {
        let ctx = ctx.into_inner().get_mut();
        ctx.egui_wants_pointer_input() || ctx.egui_wants_keyboard_input()
    } else {
        false
    };
    wants_focus.set_if_neq(EguiWantsFocus(new_wants_focus));
}

pub fn mouse_input(
    mut commands: Commands,
    mouse_button_input: Res<ButtonInput<MouseButton>>,
    // the window (so we can read the current cursor position)
    window: Single<&Window, With<PrimaryWindow>>,
    // camera transform
    camera_single: Single<(&Camera, &GlobalTransform), With<FloorCamera>>,
    mut prev_hovered_grid_tile: ResMut<HoveredGridTile>,
    hover_map: Res<HoverMap>,
    ui_nodes: Query<(), With<Node>>,
) {
    // Курсор над bevy_ui-панелью — мировой ввод не обрабатываем, иначе клик по
    // кнопке уходит ещё и в тайл под ней. egui-гейт (`EguiWantsFocus`) — про другой стек.
    if hover_map
        .values()
        .flat_map(|pointer_map| pointer_map.keys())
        .any(|entity| ui_nodes.contains(*entity))
    {
        return;
    }

    let (camera, camera_transform) = *camera_single;
    if let Some(world_position) = window
        .cursor_position()
        .and_then(|cursor| camera.viewport_to_world(camera_transform, cursor).ok())
        .map(|ray| ray.origin.truncate())
    {
        let grid_tile = world_position.world_pos_to_grid();
        if !Navmesh::is_in_range(grid_tile.x, grid_tile.y) {
            return;
        };

        let is_new_hover = match prev_hovered_grid_tile.0 {
            Some(vec) => vec != grid_tile,
            None => true,
        };

        if is_new_hover {
            prev_hovered_grid_tile.0 = Some(grid_tile);
            commands.trigger(log_event!(HoverEvent(grid_tile)));
        }
    }

    if mouse_button_input.just_pressed(MouseButton::Left)
        && let Some(world_position) = window
            .cursor_position()
            .and_then(|cursor| camera.viewport_to_world(camera_transform, cursor).ok())
            .map(|ray| ray.origin.truncate())
    {
        commands.trigger(log_event!(ClickStage0Event(
            world_position.world_pos_to_grid()
        )));
    }
}
