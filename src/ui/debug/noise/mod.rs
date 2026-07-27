use crate::prelude::*;
mod components;
mod systems;
mod utils;
pub use self::{components::*, systems::*, utils::*};
use crate::config::DebugNoiseState;
use crate::map::generate_map;

pub struct DebugNoisePlugin;
impl Plugin for DebugNoisePlugin {
    fn build(&self, app: &mut App) {
        // Один и тот же спавнер на три «видимых» варианта: в `OnEnter(X)` ресурс
        // `State<DebugNoiseState>` уже равен X (см. `internal_apply_state_transition`),
        // поэтому системе достаточно прочитать текущее состояние.
        app.add_sub_state::<DebugNoiseState>()
            .add_observer(on_rebuild_map_complete)
            .add_systems(
                OnEnter(DebugNoiseState::HeightNoise),
                spawn_current_noise_visual,
            )
            .add_systems(
                OnEnter(DebugNoiseState::HumidityNoise),
                spawn_current_noise_visual,
            )
            .add_systems(
                OnEnter(DebugNoiseState::PropsNoise),
                spawn_current_noise_visual,
            )
            .add_systems(
                OnExit(AppState::Loading),
                insert_unsynced_noise_texture.after(generate_map),
            );

        // В отличие от grid/navmesh начальное значение не уезжает в `Default`:
        // `DebugNoiseState` — тип из конфига, и `Default`, читающий `config()`,
        // замкнул бы конфиг на самого себя. Поэтому дефолт остаётся `Hidden`,
        // а конфиг применяется при входе в `Playing`.
        let init_noise_state = config().debug.noise_state.clone();
        if init_noise_state != DebugNoiseState::Hidden {
            app.add_systems(
                OnEnter(AppState::Playing),
                move |mut next_state: ResMut<NextState<DebugNoiseState>>| {
                    next_state.set(init_noise_state.clone());
                },
            );
        }
    }
}
