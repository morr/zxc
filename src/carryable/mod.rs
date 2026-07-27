use crate::prelude::*;
mod components;
mod systems;
pub use self::components::*;
use self::systems::{
    on_merge_carryable, on_spawn_carryable, on_store_carryable, spawn_initial_items,
};

pub struct CarryablePlugin;

impl Plugin for CarryablePlugin {
    fn build(&self, app: &mut App) {
        // Без гейта по состоянию: эти наблюдатели ведут учёт мира (FoodStock,
        // TasksQueue, оккупация навмеша), а `spawn_initial_items` триггерит
        // `SpawnCarryableEvent` ещё в `OnExit(Loading)` — потерянное событие
        // означало бы недосчитанную еду и висящую оккупацию.
        app.register_type::<Carryable>()
            .register_type::<CarryableFoodMarker>()
            .register_type::<CarriedBy>()
            .register_type::<Carrying>()
            .register_type::<FoodStock>()
            // reflect-registered event: can be triggered over BRP
            .register_type::<SpawnCarryableEvent>();

        app.init_resource::<FoodStock>()
            .add_observer(on_spawn_carryable)
            .add_observer(on_store_carryable)
            .add_observer(on_merge_carryable)
            .add_systems(OnExit(AppState::Loading), spawn_initial_items);
    }
}
