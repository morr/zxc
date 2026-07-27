use crate::prelude::*;
mod components;
mod systems;
pub use self::components::*;
use self::systems::{on_work_complete, progress_work};

pub struct WorkablePlugin;

impl Plugin for WorkablePlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<Workable>();
        workable_state::register_types(app);

        app.add_observer(on_work_complete.run_if(in_state(AppState::Playing)))
            .add_systems(
                FixedUpdate,
                progress_work.run_if(in_state(AppState::Playing)),
            );
    }
}
