use crate::prelude::*;
mod components;
mod systems;
pub use self::components::*;
use self::systems::{
    interpolate_movable_transforms, move_moving_entities, on_movable_added_init_sim_position,
    on_pawn_death_stop_movement, snapshot_previous_sim_positions,
};

pub struct MovablePlugin;

impl Plugin for MovablePlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<Movable>()
            .register_type::<MovableStateMovingTag>()
            .register_type::<SimPosition>()
            .register_type::<PreviousSimPosition>();

        app.add_observer(on_movable_added_init_sim_position)
            .add_observer(on_pawn_death_stop_movement.run_if(in_state(AppState::Playing)))
            // Симуляция движения — фиксированным шагом, визуальный `Transform` —
            // интерполяцией после цикла фиксированных шагов (идиома из
            // `examples/movement/physics_in_fixed_timestep.rs`).
            .add_systems(
                FixedUpdate,
                (snapshot_previous_sim_positions, move_moving_entities)
                    .chain()
                    .run_if(in_state(AppState::Playing)),
            )
            .add_systems(
                RunFixedMainLoop,
                interpolate_movable_transforms
                    .in_set(RunFixedMainLoopSystems::AfterFixedMainLoop)
                    .run_if(in_state(AppState::Playing)),
            );
    }
}
