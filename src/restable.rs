use crate::commandable::CommandType;
use crate::commandable::Commandable;
use crate::commandable::ToRestCommand;
use crate::prelude::*;
use bevy_inspector_egui::prelude::InspectorOptions;
use bevy_inspector_egui::prelude::ReflectInspectorOptions;
use std::mem;

pub struct RestablePlugin;

impl Plugin for RestablePlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<Restable>()
            .add_systems(Update, progress_fatigue.run_if(in_state(AppState::Playing)));
    }
}

#[derive(Component, Debug, InspectorOptions, Reflect)]
#[reflect(Component, InspectorOptions)]
pub struct Restable {
    pub fatigue: f32,
    pub state: RestableState,
}

#[derive(EntityEvent, Debug)]
pub struct RestCompleteEvent {
    pub entity: Entity,
}

#[derive(Debug, Clone, PartialEq, Reflect)]
pub enum RestableState {
    Activity,
    Resting(f32),
    Dead,
}

const FATIGUE_FRESH: f32 = 0.;
const FATIGUE_OVERFLOW: f32 = 100.;

impl Default for Restable {
    fn default() -> Self {
        Self {
            fatigue: FATIGUE_FRESH,
            state: RestableState::Activity,
        }
    }
}

impl Restable {
    pub fn is_fresh(&self) -> bool {
        self.fatigue <= FATIGUE_FRESH
    }

    pub fn is_overflowed(&self) -> bool {
        self.fatigue >= FATIGUE_OVERFLOW
    }

    pub fn progress_fatigue(&mut self, time_amount: f32) {
        let amount = match self.state {
            RestableState::Activity => time_amount * config().restable.activity_cost_per_second,
            RestableState::Resting(sleep_quality_multiplier) => {
                config().restable.resting_cost_per_second * time_amount * sleep_quality_multiplier
            }
            RestableState::Dead => 0.0,
        };

        self.fatigue = (self.fatigue + amount).clamp(FATIGUE_FRESH, FATIGUE_OVERFLOW);
    }

    pub fn change_state(&mut self, new_state: RestableState, entity: Entity) -> RestableState {
        log_state_change!(
            "RestableState({:?}).state {:?} => {:?}",
            entity,
            self.state,
            new_state
        );
        mem::replace(&mut self.state, new_state)
    }

    pub fn sleep_quality_multiplier(is_sleep_in_bed: bool) -> f32 {
        match is_sleep_in_bed {
            true => config().restable.resting_on_bed_multiplier,
            false => config().restable.resting_on_ground_multiplier,
        }
    }
}

const NEEDS_TICK_INTERVAL: f32 = 0.25;

fn progress_fatigue(
    mut commands: Commands,
    time: Res<Time>,
    mut tick_acc: Local<f32>,
    mut query: Query<(Entity, &mut Restable, &mut Commandable)>,
) {
    *tick_acc += time.delta_secs();
    if *tick_acc < NEEDS_TICK_INTERVAL {
        return;
    }
    let time_amount = *tick_acc;
    *tick_acc = 0.0;

    for (commandable_entity, mut restable, mut commandable) in query.iter_mut() {
        let wasnt_fresh = !restable.is_fresh();
        let wasnt_overflowed = !restable.is_overflowed();

        restable.progress_fatigue(time_amount);

        if wasnt_overflowed && restable.is_overflowed() {
            commandable.set_queue(
                CommandType::ToRest(ToRestCommand { commandable_entity }),
                commandable_entity,
                &mut commands,
            );
        }

        if wasnt_fresh && restable.is_fresh() {
            commands.trigger(log_event!(RestCompleteEvent {
                entity: commandable_entity
            }))
        }
    }
}
