use crate::carryable::Carryable;
use crate::carryable::FoodStock;
use crate::commandable::Commandable;
use crate::interrupt_commandable_commands_queue;
use crate::map::WorldTranslationHelper;
use crate::movable::SimPosition;
use crate::navigation::ArcNavmesh;
use crate::pawn::Pawn;
use crate::prelude::*;
pub struct PickUpItemCommandPlugin;

impl Plugin for PickUpItemCommandPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(execute_command.run_if(in_state(AppState::Playing)));
    }
}

#[derive(EntityEvent, Debug, Clone, Reflect, PartialEq, Eq)]
pub struct PickUpItemCommand {
    #[event_target]
    pub commandable_entity: Entity,
    pub carryable_entity: Entity,
}

#[allow(clippy::too_many_arguments)]
fn execute_command(
    event: On<PickUpItemCommand>,
    mut commands: Commands,
    // `SimPosition`, а не `Transform`: сравнение тайлов пешки и предмета должно
    // идти по сим-позиции — визуальная на границе тайла отстаёт.
    mut commandable_query: Query<(&mut Commandable, &SimPosition), With<Pawn>>,
    carryable_query: Query<(&Carryable, &Transform)>,
    arc_navmesh: ResMut<ArcNavmesh>,
    mut food_stock: ResMut<FoodStock>,
) -> Result {
    let PickUpItemCommand {
        commandable_entity,
        carryable_entity,
    } = *event;

    // Пешка исчезла — выходим; ошибка уезжает в `FallbackErrorHandler`
    // (настроен на `warn` в `main.rs`).
    let (mut commandable, commandable_sim_position) =
        commandable_query.get_mut(commandable_entity)?;

    // Предмет исчез — это не выход, а прерывание очереди команд пешки.
    let Ok((carryable, carryable_transform)) = carryable_query.get(carryable_entity) else {
        warn!(
            "Interrupting commands queue: carryable entity {:?} is gone",
            carryable_entity
        );
        interrupt_commandable_commands_queue!(commands, commandable_entity);
        return Ok(());
    };

    let commandable_grid_tile = commandable_sim_position.world_pos_to_grid();
    let carryable_grid_tile = carryable_transform.world_pos_to_grid();

    if commandable_grid_tile != carryable_grid_tile {
        warn!("commandable_grid_tile != carryable_grid_tile");
        interrupt_commandable_commands_queue!(commands, commandable_entity);
        return Ok(());
    }

    carryable.pick_up(
        carryable_entity,
        commandable_entity,
        commandable_grid_tile,
        &mut commands,
        &mut arc_navmesh.write(),
        &mut food_stock,
    );

    commandable.complete_executing(commandable_entity, &mut commands);

    Ok(())
}

// The command is executed and completed within the same system (execute_command),
// so there won't be any interruption to handle.
// fn on_internal_interrupts(
//     event: On<InternalCommandInterruptEvent>,
//     mut commands: Commands,
// ) {
// }
