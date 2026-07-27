use crate::map::grid_tile_edge_to_world;
use crate::prelude::*;
/// Sub-state от `Playing`: вне игры слоя не существует, а начальное значение
/// берётся из конфига — отдельная система-инициализатор больше не нужна.
#[derive(Debug, Clone, Eq, PartialEq, Hash, SubStates)]
#[source(AppState = AppState::Playing)]
pub enum DebugGridState {
    Hidden,
    Visible,
}

impl Default for DebugGridState {
    fn default() -> Self {
        if config().debug.is_grid {
            Self::Visible
        } else {
            Self::Hidden
        }
    }
}

pub struct DebugGridPlugin;
impl Plugin for DebugGridPlugin {
    fn build(&self, app: &mut App) {
        // `in_state(AppState::Playing)` больше не нужен: вне `Playing`
        // sub-state не существует, и `in_state` на нём даёт false.
        app.add_sub_state::<DebugGridState>().add_systems(
            Update,
            render_grid.run_if(in_state(DebugGridState::Visible)),
        );
    }
}

pub fn render_grid(mut gizmos: Gizmos) {
    for i in -config().grid.half_size..config().grid.half_size {
        gizmos.line_2d(
            Vec2::new(
                grid_tile_edge_to_world(-config().grid.half_size),
                grid_tile_edge_to_world(i),
            ),
            Vec2::new(
                grid_tile_edge_to_world(config().grid.half_size),
                grid_tile_edge_to_world(i),
            ),
            Color::srgba(0.2, 0.2, 0.2, 0.5),
        );
    }

    for i in -config().grid.half_size..config().grid.half_size {
        gizmos.line_2d(
            Vec2::new(
                grid_tile_edge_to_world(i),
                grid_tile_edge_to_world(-config().grid.half_size),
            ),
            Vec2::new(
                grid_tile_edge_to_world(i),
                grid_tile_edge_to_world(config().grid.half_size),
            ),
            Color::srgba(0.2, 0.2, 0.2, 0.5),
        );
    }

    gizmos.line_2d(
        Vec2::new(0.0, 0.0),
        Vec2::new(config().grid.size as f32 * config().tile.size, 0.0),
        Color::srgb(1.0, 0.0, 0.0),
    );

    gizmos.line_2d(
        Vec2::new(0.0, 0.0),
        Vec2::new(0.0, config().grid.size as f32 * config().tile.size),
        Color::srgb(0.0, 1.0, 0.0),
    );
}
